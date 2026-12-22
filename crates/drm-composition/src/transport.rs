use super::*;

impl Core {
    /// Queue the first request only on the owned DRMF transport.
    #[allow(dead_code)]
    pub fn dispatch_drmf_generate(
        &mut self,
        id: &str,
        worker: WorkerId,
        prompt: String,
        max_new_tokens: u32,
    ) -> Result<(), CoreError> {
        self.verify_worker_generation(worker, id)?;
        let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
        let transport = active.drmf.as_mut().ok_or(CoreError::Lifecycle)?;
        if active.scope_exited || !transport.gate.is_negotiated() || transport.eof != [false, false]
        {
            return Err(CoreError::Lifecycle);
        }
        let generate = transport
            .gate
            .generate(&prompt, max_new_tokens)
            .map_err(|_| CoreError::Configuration)?;
        if transport.outgoing.enqueue(generate).is_err() {
            transport.gate.cancel();
            return Err(CoreError::Lifecycle);
        }
        Ok(())
    }

    /// Bind independent, trusted launch channels to an already owned worker.
    #[allow(dead_code, clippy::too_many_arguments)]
    pub fn bind_drmf_channels(
        &mut self,
        id: &str,
        epoch: String,
        wire_id: u64,
        expected_build: String,
        prompt: String,
        control: impl std::io::Read + Send + 'static,
        text: impl std::io::Read + Send + 'static,
        writer: impl std::io::Write + Send + 'static,
    ) -> Result<(), CoreError> {
        let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
        if wire_id == 0
            || active.worker.is_none()
            || active.scope_exited
            || active.piped
            || active.drmf_bound
            || active.drmf.is_some()
            || !active.drmf_closing.is_empty()
            || active.drmf_closing_writer.is_some()
        {
            return Err(CoreError::Lifecycle);
        }
        // Reject a substituted stream epoch before spawning readers or sending Hello.
        let admitted = active.chat.snapshot().map_err(CoreError::Chat)?;
        if admitted.stream_epoch != epoch {
            return Err(CoreError::Configuration);
        }
        let gate = drm_llm::protocol::GenerationGate::new(expected_build, prompt, wire_id)
            .map_err(|_| CoreError::Configuration)?;
        let outgoing = drm_llm::protocol::OutgoingControl::start(writer);
        if outgoing.enqueue(gate.hello()).is_err() {
            // Dropping the already owned writer eventually closes its endpoint.
            return Err(CoreError::Lifecycle);
        }
        active.drmf_bound = true;
        active.drmf = Some(DrmfTransport {
            wire_id,
            epoch,
            incoming: drm_llm::protocol::IncomingChannels::start(control, text),
            outgoing,
            gate,
            eof: [false; 2],
        });
        Ok(())
    }

    /// Bind the pipes from the same owned child, never from a caller payload.
    #[allow(dead_code)]
    pub(crate) fn bind_piped_generation_worker(
        &mut self,
        id: &str,
        mut child: std::process::Child,
        now: Instant,
    ) -> Result<WorkerId, (CoreError, std::process::Child)> {
        let (Some(stdout), Some(stdin)) = (child.stdout.take(), child.stdin.take()) else {
            return Err((CoreError::Configuration, child));
        };
        let worker = self.bind_generation_worker(id, child, now)?;
        let active = self.generations.get_mut(id).expect("bound generation");
        active.piped = true;
        active.transport = Some(drm_runtime::transport::PipeTransport::start(
            std::io::BufReader::new(stdout),
            stdin,
        ));
        Ok(worker)
    }

    /// Poll the owned scopes. Retain the durable coordinator and reservation
    /// until all available worker frames have been drained by the host.
    #[allow(dead_code)]
    pub(crate) fn poll_generation_workers(&mut self, now: Instant) -> Vec<WorkerEvent> {
        let events = self.workers.poll(now);
        for event in &events {
            if let WorkerEvent::Exited { id, .. } = event {
                for active in self.generations.values_mut() {
                    if active.worker == Some(*id) {
                        active.scope_exited = true;
                    }
                }
            }
        }
        events
    }

    /// Drain a bounded batch from the owned channel. The decoder is supplied
    /// by the trusted engine adapter, not by the worker.
    #[allow(dead_code)]
    pub(crate) fn pump_generation_transport(
        &mut self,
        id: &str,
        now: Instant,
        mut decode: impl FnMut(&mut Self, WorkerId, &[u8]) -> Result<(), CoreError>,
    ) -> Result<bool, CoreError> {
        let mut fault = false;
        for _ in 0..8 {
            let active = self.generations.get(id).ok_or(CoreError::Lifecycle)?;
            let Some(transport) = &active.transport else {
                break;
            };
            let worker = active.worker.ok_or(CoreError::Lifecycle)?;
            for _ in 0..8 {
                match transport.writes().try_recv() {
                    Ok(Ok(())) => {}
                    Ok(Err(_)) => {
                        fault = true;
                        break;
                    }
                    Err(_) => break,
                }
            }
            if fault {
                break;
            }
            match transport.incoming().try_recv() {
                Ok(Ok(Some(frame))) => {
                    if decode(self, worker, &frame).is_err() {
                        fault = true;
                        break;
                    }
                }
                Ok(Ok(None)) => {
                    let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
                    active.closing_transport = active.transport.take().map(|t| t.close());
                    break;
                }
                Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    fault = true;
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
        if fault {
            let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
            active.closing_transport = active.transport.take().map(|t| t.close());
            if !active.scope_exited {
                let worker = active.worker.ok_or(CoreError::Lifecycle)?;
                self.workers
                    .request_stop(worker, now)
                    .map_err(|_| CoreError::Lifecycle)?;
            }
        }
        let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
        if let Some(closing) = active.closing_transport.take() {
            match closing.try_join() {
                Ok(Ok(())) => {}
                Ok(Err(_)) => return Err(CoreError::Lifecycle),
                Err(pending) => active.closing_transport = Some(pending),
            }
        }
        Ok(active.scope_exited && active.transport.is_none() && active.closing_transport.is_none())
    }

    /// Translate canonical DRMF frames using the host-owned generation binding.
    /// The wire identity is never used to select another Core generation.
    #[allow(dead_code)]
    pub(crate) fn accept_drmf_frame(
        &mut self,
        worker: WorkerId,
        id: &str,
        epoch: &str,
        wire_id: u64,
        frame: drm_llm::protocol::Frame,
    ) -> Result<(), CoreError> {
        use drm_llm::protocol::{Control, Frame, TerminalState};
        self.verify_worker_generation(worker, id)?;
        if wire_id == 0 {
            return Err(CoreError::Configuration);
        }
        let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
        let Some(transport) = active.drmf.as_mut() else {
            return Err(CoreError::Configuration);
        };
        if matches!(&frame, Frame::Control(Control::HelloAck { .. })) {
            if let Frame::Control(ack) = &frame {
                return transport
                    .gate
                    .accept_ack(ack)
                    .map_err(|_| CoreError::Configuration);
            }
        }
        if !transport.gate.is_dispatched() {
            return Err(CoreError::Lifecycle);
        }
        match frame {
            Frame::Text {
                generation_id,
                sequence,
                text,
            } if generation_id == wire_id => self.accept_worker_delta(
                worker,
                drm_contracts::dto::Delta {
                    generation_id: id.into(),
                    stream_epoch: epoch.into(),
                    seq: sequence.into(),
                    append_utf8: text,
                },
            ),
            Frame::Control(Control::Terminal {
                generation_id,
                through_sequence,
                state,
            }) if generation_id == wire_id => {
                let state = match state {
                    TerminalState::Completed => drm_contracts::GenerationState::Completed,
                    TerminalState::Cancelled => drm_contracts::GenerationState::Cancelled,
                    TerminalState::Failed => drm_contracts::GenerationState::Failed,
                };
                self.accept_worker_terminal(worker, id, epoch, through_sequence.into(), state)
            }
            _ => Err(CoreError::Configuration),
        }
    }

    /// Internal worker protocol: tab-separated identity, epoch, sequence and
    /// payload. Delta payload is hexadecimal UTF-8, including newlines.
    #[allow(dead_code)]
    pub(crate) fn decode_worker_frame(
        &mut self,
        worker: WorkerId,
        frame: &[u8],
    ) -> Result<(), CoreError> {
        let text = std::str::from_utf8(frame).map_err(|_| CoreError::Configuration)?;
        let text = text.strip_suffix('\r').unwrap_or(text);
        let mut fields = text.splitn(5, '\t');
        let kind = fields.next().ok_or(CoreError::Configuration)?;
        let id = fields.next().ok_or(CoreError::Configuration)?;
        let epoch = fields.next().ok_or(CoreError::Configuration)?;
        let seq = fields
            .next()
            .ok_or(CoreError::Configuration)?
            .parse()
            .map_err(|_| CoreError::Configuration)?;
        let payload = fields.next().ok_or(CoreError::Configuration)?;
        match kind {
            "delta" => self.accept_worker_delta(
                worker,
                drm_contracts::dto::Delta {
                    generation_id: id.into(),
                    stream_epoch: epoch.into(),
                    seq,
                    append_utf8: Self::decode_delta_payload(payload)?,
                },
            ),
            "terminal" => {
                let state = match payload {
                    "completed" => drm_contracts::GenerationState::Completed,
                    "cancelled" => drm_contracts::GenerationState::Cancelled,
                    "failed" => drm_contracts::GenerationState::Failed,
                    _ => return Err(CoreError::Configuration),
                };
                self.accept_worker_terminal(worker, id, epoch, seq, state)
            }
            _ => Err(CoreError::Configuration),
        }
    }

    pub(crate) fn decode_delta_payload(payload: &str) -> Result<String, CoreError> {
        if payload.len() % 2 != 0 || payload.len() > 128 * 1024 {
            return Err(CoreError::Configuration);
        }
        let bytes = payload
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let digit = |b: u8| (b as char).to_digit(16).ok_or(CoreError::Configuration);
                Ok((digit(pair[0])? * 16 + digit(pair[1])?) as u8)
            })
            .collect::<Result<Vec<_>, CoreError>>()?;
        String::from_utf8(bytes).map_err(|_| CoreError::Configuration)
    }

    /// Host service entry point. Call off the UI thread while workers are owned.
    pub fn service_workers(&mut self, now: Instant) -> Result<(), CoreError> {
        self.poll_llm_quarantine(now);
        self.poll_generation_workers(now);
        self.tick_drmf_generations(now)?;
        self.tick_piped_generations(now)
    }

    /// Poll both bounded DRMF streams fairly; never join a live I/O thread.
    #[allow(dead_code)]
    pub(crate) fn tick_drmf_generations(&mut self, now: Instant) -> Result<(), CoreError> {
        use std::sync::mpsc::TryRecvError;
        let ids: Vec<_> = self
            .generations
            .iter()
            .filter(|(_, active)| active.drmf_bound)
            .map(|(id, _)| id.clone())
            .collect();
        let mut join_failed = false;
        for id in ids {
            let mut fault = false;
            for channel in 0..2 {
                for _ in 0..8 {
                    let active = self.generations.get_mut(&id).ok_or(CoreError::Lifecycle)?;
                    let Some(transport) = active.drmf.as_mut() else {
                        break;
                    };
                    if transport.eof[channel] {
                        break;
                    }
                    let rx = if channel == 0 {
                        &transport.incoming.control
                    } else {
                        &transport.incoming.text
                    };
                    match rx.try_recv() {
                        Ok(Ok(Some(frame))) => {
                            let worker = active.worker.ok_or(CoreError::Lifecycle)?;
                            let epoch = transport.epoch.clone();
                            let wire_id = transport.wire_id;
                            if self
                                .accept_drmf_frame(worker, &id, &epoch, wire_id, frame)
                                .is_err()
                            {
                                fault = true;
                                break;
                            }
                        }
                        Ok(Ok(None)) => {
                            transport.eof[channel] = true;
                            break;
                        }
                        Err(TryRecvError::Empty) => break,
                        _ => {
                            fault = true;
                            break;
                        }
                    }
                }
                if fault {
                    break;
                }
            }
            let active = self.generations.get_mut(&id).ok_or(CoreError::Lifecycle)?;
            if let Some(transport) = &active.drmf {
                for _ in 0..8 {
                    match transport.outgoing.results.try_recv() {
                        Ok(Ok(())) => {}
                        Err(TryRecvError::Empty) => break,
                        _ => {
                            fault = true;
                            break;
                        }
                    }
                }
                if fault || transport.eof == [true, true] {
                    let transport = active.drmf.take().expect("checked transport");
                    active.drmf_closing.extend(transport.incoming.close());
                    active.drmf_closing_writer = Some(transport.outgoing.close());
                    if !active.scope_exited {
                        self.workers
                            .request_stop(active.worker.ok_or(CoreError::Lifecycle)?, now)
                            .map_err(|_| CoreError::Lifecycle)?;
                    }
                }
            }
            if let Some(writer) = active.drmf_closing_writer.take() {
                match writer.try_join() {
                    Ok(Ok(())) => {}
                    Ok(Err(_)) => join_failed = true,
                    Err(pending) => active.drmf_closing_writer = Some(pending),
                }
            }
            if active
                .drmf_closing
                .iter()
                .all(|handle| handle.is_finished())
            {
                for handle in active.drmf_closing.drain(..) {
                    join_failed |= handle.join().is_err();
                }
            }
            if active.scope_exited
                && active.drmf.is_none()
                && active.drmf_closing.is_empty()
                && active.drmf_closing_writer.is_none()
            {
                self.finish_generation_after_scope_exit(&id)?;
            }
        }
        if join_failed {
            Err(CoreError::Lifecycle)
        } else {
            Ok(())
        }
    }

    /// Drive process observation, frame drain and durable completion together.
    #[allow(dead_code)]
    pub(crate) fn tick_piped_generations(&mut self, now: Instant) -> Result<(), CoreError> {
        let ids: Vec<_> = self
            .generations
            .iter()
            .filter(|(_, active)| active.piped)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if self.pump_generation_transport(&id, now, Self::decode_worker_frame)? {
                self.finish_generation_after_scope_exit(&id)?;
            }
        }
        Ok(())
    }
}
