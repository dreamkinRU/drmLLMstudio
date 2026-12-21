//! Typed composition candidate. Explicit activation only; no external IPC gateway.
#![forbid(unsafe_code)]
use drm_contracts::dto::{CancelGenerationResult, Command, OperationRequest};
use drm_policy::{
    Action, Authorization, ChallengeId, Decision, Grant, PolicyEngine, PolicyError, Scope,
};
use drm_resources::{Budget, Reservation, ResourceGovernor, Snapshot};
use drm_runtime::{
    worker::{WorkerEvent, WorkerId, WorkerSupervisor},
    Runtime, RuntimeState, RuntimeStatus,
};
use drm_storage::{GenerationRecord, HistoryEntry, Receipt, StorageError, StorageWorker, Write};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoreError {
    Configuration,
    Lifecycle,
    Storage,
    StorageFailure(StorageError),
    WorkersActive,
    Resources,
    Policy(PolicyError),
    Unsupported,
    Chat(durable_chat::ChatError),
}

#[derive(Debug)]
pub enum CoreResult {
    Status(RuntimeStatus),
    Hardware(Box<drm_platform::HardwarePassport>),
    SessionCreated { session_id: String, replay: bool },
    HistoricalGeneration(Box<GenerationRecord>),
    History(Vec<HistoryEntry>),
    Cancellation(CancelGenerationResult),
}

#[derive(Debug)]
pub enum CoreReply {
    Completed(CoreResult),
    ConfirmationRequired(ChallengeId),
    Rejected,
}

/// Map a durable storage record into the shared adapter DTO (contract v0.1).
/// Trusted composition-root boundary: call only after Core ownership checks pass.
pub fn history_record_dto(record: &GenerationRecord) -> drm_contracts::dto::HistoryRecord {
    drm_contracts::dto::HistoryRecord {
        generation_id: record.id.clone(),
        session_id: record.session_id.clone(),
        prompt: record.prompt.clone(),
        text: record.text.clone(),
        state: record.state,
        persisted_seq: record.persisted_seq,
    }
}

pub struct Core {
    runtime: Runtime,
    storage: Option<Arc<StorageWorker>>,
    policy: PolicyEngine,
    resources: Arc<ResourceGovernor>,
    workers: WorkerSupervisor<Arc<Reservation>>,
    revision: u64,
    generations: BTreeMap<String, ActiveGeneration>,
    llm_quarantine: Vec<llm_session::Coordinator<Arc<Reservation>, std::process::Child>>,
    llm_retry_after: Option<Instant>,
}
/// Resolved by the trusted host, never from IPC resource estimates.
pub struct GenerationLaunch {
    pub generation_id: String,
    pub epoch: String,
    pub instance_id: String,
    pub profile_id: String,
    pub profile_snapshot: String,
    pub resources: drm_resources::Request,
}

/// Local CPU Product First coordinator. The host chooses the model and owns
/// the process; this is not an AppContainer or release-trust assertion.
pub struct LocalChat {
    chat: durable_chat::DurableChat<'static>,
    generation: String,
    epoch: String,
    through: drm_contracts::Sequence,
}

impl LocalChat {
    /// Each published fragment has already been committed to SQLite.
    pub fn append(&mut self, fragment: &str) -> Result<drm_contracts::dto::Snapshot, CoreError> {
        let next = self.through.checked_next().ok_or(CoreError::Lifecycle)?;
        self.chat
            .accept_delta(drm_contracts::dto::Delta {
                generation_id: self.generation.clone(),
                stream_epoch: self.epoch.clone(),
                seq: next,
                append_utf8: fragment.to_owned(),
            })
            .map_err(CoreError::Chat)?;
        self.through = next;
        self.chat.snapshot().map_err(CoreError::Chat)
    }

    /// May only be called after the host has reaped the local worker process.
    pub fn finish(&mut self, state: drm_contracts::GenerationState) -> Result<(), CoreError> {
        self.chat
            .accept_terminal(&self.generation, &self.epoch, self.through, state)
            .map_err(CoreError::Chat)
    }

    /// Local resident mode only: the owning desktop receives an ordered
    /// terminal with an exact committed watermark after the worker has dropped
    /// the request context. Unlike the protected path, the idle local process
    /// may retain model weights. On any failure or cancellation the host must
    /// reap the child and use finish(), not this success-only entry point.
    pub fn finish_resident_turn(&mut self) -> Result<(), CoreError> {
        self.chat
            .accept_terminal(
                &self.generation,
                &self.epoch,
                self.through,
                drm_contracts::GenerationState::Completed,
            )
            .map_err(CoreError::Chat)
    }

    pub fn interrupt_after_scope_exit(&mut self) -> Result<(), CoreError> {
        self.chat
            .interrupt_after_scope_exit()
            .map_err(CoreError::Chat)
    }
}

struct DrmfTransport {
    wire_id: u64,
    epoch: String,
    incoming: drm_llm::protocol::IncomingChannels,
    outgoing: drm_llm::protocol::OutgoingControl,
    gate: drm_llm::protocol::GenerationGate,
    eof: [bool; 2],
}

struct ActiveGeneration {
    chat: durable_chat::DurableChat<'static>,
    _reservation: Arc<Reservation>,
    worker: Option<WorkerId>,
    scope_exited: bool,
    piped: bool,
    drmf: Option<DrmfTransport>,
    drmf_bound: bool,
    drmf_closing: Vec<std::thread::JoinHandle<()>>,
    drmf_closing_writer: Option<drm_llm::protocol::ClosingControl>,
    transport: Option<drm_runtime::transport::PipeTransport>,
    closing_transport: Option<drm_runtime::transport::ClosingTransport>,
}

impl Core {
    /// No disk access, GPU query, external model or process started by construction.
    pub fn new(budget: Budget) -> Result<Self, CoreError> {
        Ok(Self {
            runtime: Runtime::new(),
            storage: None,
            policy: PolicyEngine::new(),
            resources: Arc::new(
                ResourceGovernor::new(budget).map_err(|_| CoreError::Configuration)?,
            ),
            workers: WorkerSupervisor::new(
                Duration::from_secs(30),
                Duration::from_secs(30),
                Duration::from_secs(5),
            )
            .map_err(|_| CoreError::Configuration)?,
            revision: 0,
            generations: BTreeMap::new(),
            llm_quarantine: Vec::new(),
            llm_retry_after: None,
        })
    }

    /// Keep a transferred worker, its IPC endpoints and reservation owned until
    /// the entire process scope has exited and its channel threads are drained.
    pub fn quarantine_llm(
        &mut self,
        coordinator: llm_session::Coordinator<Arc<Reservation>, std::process::Child>,
    ) {
        self.llm_quarantine.push(coordinator);
    }

    /// Drive quarantined sessions through an explicit host service tick.
    pub fn poll_llm_quarantine(&mut self, now: Instant) -> usize {
        let before = self.llm_quarantine.len();
        let retry = self.llm_retry_after.is_none_or(|deadline| now >= deadline);
        if retry {
            self.llm_retry_after = now.checked_add(Duration::from_secs(5));
        }
        self.llm_quarantine.retain_mut(|coordinator| {
            if retry {
                let _ = coordinator.retry_quarantined(now);
            }
            coordinator.tick(now).is_none()
        });
        before - self.llm_quarantine.len()
    }

    pub fn quarantined_llm_count(&self) -> usize {
        self.llm_quarantine.len()
    }

    fn next_revision(&self) -> Result<u64, CoreError> {
        self.revision.checked_add(1).ok_or(CoreError::Lifecycle)
    }

    pub fn start(&mut self) -> Result<(), CoreError> {
        let next = self.next_revision()?;
        self.runtime.start().map_err(|_| CoreError::Lifecycle)?;
        self.revision = next;
        Ok(())
    }

    pub fn status(&self) -> RuntimeStatus {
        self.runtime.status()
    }

    pub fn storage_active(&self) -> bool {
        self.storage.is_some()
    }

    /// Trusted internal path selection only. No UI command is exposed here.
    pub fn activate_storage(&mut self, path: PathBuf) -> Result<(), CoreError> {
        if self.status().state != RuntimeState::Ready || self.storage.is_some() {
            return Err(CoreError::Lifecycle);
        }
        let next = self.next_revision()?;
        self.storage = Some(Arc::new(
            StorageWorker::start(path).map_err(|_| CoreError::Storage)?,
        ));
        self.revision = next;
        Ok(())
    }

    pub fn hardware_snapshot(&self) -> Result<drm_platform::HardwarePassport, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        Ok(drm_platform::discover())
    }

    pub fn resource_snapshot(&self) -> Result<Snapshot, CoreError> {
        self.resources.snapshot().map_err(|_| CoreError::Resources)
    }

    /// Number of retained generation coordinators, including unresolved writes.
    pub fn active_generations(&self) -> usize {
        self.generations.len()
    }

    /// Admit under the authenticated local principal and existing policy.
    pub fn admit_process_generation(
        &mut self,
        request: OperationRequest,
        launch: &GenerationLaunch,
    ) -> Result<(), CoreError> {
        let caller = Self::process_principal()?;
        self.authorize_generation(&caller, request, launch)
    }

    pub fn process_generation_snapshot(
        &mut self,
        request: OperationRequest,
    ) -> Result<drm_contracts::dto::Snapshot, CoreError> {
        let caller = Self::process_principal()?;
        self.authorized_generation_snapshot(&caller, request)
    }

    /// Requests cancellation; only a worker terminal confirms completion.
    pub fn cancel_process_generation(
        &mut self,
        request: OperationRequest,
        now: Instant,
    ) -> Result<(), CoreError> {
        let caller = Self::process_principal()?;
        let Command::CancelGeneration(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        let id = params.generation_id.clone();
        let revision = self.revision.to_string();
        let Decision::Allowed(auth) = self
            .policy
            .prepare(&caller, request.clone(), &revision, now)
            .map_err(CoreError::Policy)?
        else {
            return Err(CoreError::Unsupported);
        };
        self.policy
            .consume(auth, &caller, &request, &revision, now)
            .map_err(CoreError::Policy)?;
        let record = self
            .storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_generation_owned(caller, id.clone())
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        if record.session_id != params.session_id
            || self.generation_snapshot(&id)?.stream_epoch != params.stream_epoch
        {
            return Err(CoreError::Configuration);
        }
        self.stop_generation_worker(&id, now)?;
        Ok(())
    }

    /// Host-only rollback after confirming no child was launched or adopted.
    pub fn abandon_unbound_generation(&mut self, id: &str) -> Result<(), CoreError> {
        let active = self.generations.get(id).ok_or(CoreError::Lifecycle)?;
        if active.worker.is_some() {
            return Err(CoreError::WorkersActive);
        }
        self.finish_generation_after_scope_exit(id)
    }

    /// Product First local-mode persistence, independent of protected release.
    /// The SQLite worker verifies that this process principal owns the session.
    /// This API is host-only; no caller or path is accepted from a model frame.
    pub fn start_process_local_chat(
        &mut self,
        generation: String,
        session: String,
        epoch: String,
        prompt: String,
    ) -> Result<LocalChat, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        let caller = Self::process_principal()?;
        let storage = Arc::clone(self.storage.as_ref().ok_or(CoreError::Storage)?);
        let chat = durable_chat::DurableChat::start_for_owner(
            storage,
            caller,
            generation.clone(),
            session,
            epoch.clone(),
            prompt,
            "local-cpu-gguf-v1".into(),
        )
        .map_err(CoreError::Chat)?;
        Ok(LocalChat {
            chat,
            generation,
            epoch,
            through: drm_contracts::Sequence::ZERO,
        })
    }

    /// Trusted launch adapter supplies resolved instance/profile identity,
    /// immutable profile snapshot and resource estimate, never UI estimates.
    #[allow(dead_code)]
    fn authorize_generation(
        &mut self,
        caller: &str,
        request: OperationRequest,
        launch: &GenerationLaunch,
    ) -> Result<(), CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        let Command::Generate(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        if params.instance_id != launch.instance_id || params.profile_id != launch.profile_id {
            return Err(CoreError::Configuration);
        }
        let revision = self.revision.to_string();
        let Decision::Allowed(auth) = self
            .policy
            .prepare(caller, request.clone(), &revision, Instant::now())
            .map_err(CoreError::Policy)?
        else {
            return Err(CoreError::Unsupported);
        };
        self.policy
            .consume(auth, caller, &request, &revision, Instant::now())
            .map_err(CoreError::Policy)?;
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_history_owned(caller.to_owned(), params.session_id.clone(), 1)
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        self.admit_generation_inner(
            Some(caller.to_owned()),
            launch.generation_id.clone(),
            params.session_id.clone(),
            launch.epoch.clone(),
            params.input.clone(),
            launch.profile_snapshot.clone(),
            launch.resources.clone(),
        )
    }

    /// Internal admission primitive; caller must already be authorized and
    /// supply a trusted resource estimate. Not an IPC entry point.
    #[cfg(test)]
    fn admit_generation(
        &mut self,
        id: String,
        session: String,
        epoch: String,
        prompt: String,
        profile: String,
        resources: drm_resources::Request,
    ) -> Result<(), CoreError> {
        self.admit_generation_inner(
            Some("a".into()),
            id,
            session,
            epoch,
            prompt,
            profile,
            resources,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn admit_generation_inner(
        &mut self,
        caller: Option<String>,
        id: String,
        session: String,
        epoch: String,
        prompt: String,
        profile: String,
        resources: drm_resources::Request,
    ) -> Result<(), CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        if self.generations.contains_key(&id) {
            return Err(CoreError::Lifecycle);
        }
        let storage = self.storage.as_ref().ok_or(CoreError::Storage)?;
        let reservation = self
            .resources
            .reserve(resources)
            .map_err(|_| CoreError::Resources)?;
        let chat = match caller {
            Some(caller) => durable_chat::DurableChat::start_for_owner(
                Arc::clone(storage),
                caller,
                id.clone(),
                session,
                epoch,
                prompt,
                profile,
            ),
            None => durable_chat::DurableChat::start_owned(
                Arc::clone(storage),
                id.clone(),
                session,
                epoch,
                prompt,
                profile,
            ),
        }
        .map_err(CoreError::Chat)?;
        self.generations.insert(
            id,
            ActiveGeneration {
                chat,
                _reservation: Arc::new(reservation),
                worker: None,
                scope_exited: false,
                piped: false,
                drmf: None,
                drmf_bound: false,
                drmf_closing: Vec::new(),
                drmf_closing_writer: None,
                transport: None,
                closing_transport: None,
            },
        );
        Ok(())
    }

    /// Adopt a trusted direct child only for an admitted generation.
    /// On rejection the launch adapter retains the child and must reap it.
    #[allow(dead_code)]
    pub fn bind_generation_worker(
        &mut self,
        id: &str,
        child: std::process::Child,
        now: Instant,
    ) -> Result<WorkerId, (CoreError, std::process::Child)> {
        let Some(active) = self.generations.get_mut(id) else {
            return Err((CoreError::Lifecycle, child));
        };
        if active.worker.is_some() || active.scope_exited {
            return Err((CoreError::Lifecycle, child));
        }
        let worker = self
            .workers
            .adopt_trusted_child(child, Arc::clone(&active._reservation), now)
            .map_err(|(_, child, _)| (CoreError::Lifecycle, child))?;
        active.worker = Some(worker);
        Ok(worker)
    }

    /// Host-only readiness check before dispatching the admitted prompt.
    pub fn generation_negotiated(&self, id: &str) -> Result<bool, CoreError> {
        let active = self.generations.get(id).ok_or(CoreError::Lifecycle)?;
        Ok(active.drmf.as_ref().is_some_and(|transport| {
            transport.gate.is_negotiated()
                && !transport.gate.is_dispatched()
                && !active.scope_exited
                && transport.eof == [false, false]
        }))
    }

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
    fn bind_piped_generation_worker(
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
    fn poll_generation_workers(&mut self, now: Instant) -> Vec<WorkerEvent> {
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
    fn pump_generation_transport(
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
    fn accept_drmf_frame(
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
    fn decode_worker_frame(&mut self, worker: WorkerId, frame: &[u8]) -> Result<(), CoreError> {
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

    fn decode_delta_payload(payload: &str) -> Result<String, CoreError> {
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
    fn tick_drmf_generations(&mut self, now: Instant) -> Result<(), CoreError> {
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
    fn tick_piped_generations(&mut self, now: Instant) -> Result<(), CoreError> {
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

    /// Request cancellation on the bound scope. The returned directive must
    /// be delivered by the trusted transport; it is not an acknowledgement.
    #[allow(dead_code)]
    fn stop_generation_worker(
        &mut self,
        id: &str,
        now: Instant,
    ) -> Result<Option<WorkerEvent>, CoreError> {
        let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
        let worker = active.worker.ok_or(CoreError::Lifecycle)?;
        if active.scope_exited {
            return Ok(None);
        }
        active.chat.request_cancel().map_err(CoreError::Chat)?;
        if let Some(transport) = &active.transport {
            transport.request_cancel();
        }
        if let Some(transport) = &mut active.drmf {
            transport.gate.cancel();
            transport
                .outgoing
                .request_cancel(transport.wire_id)
                .map_err(|_| CoreError::Lifecycle)?;
        }
        self.workers
            .request_stop(worker, now)
            .map_err(|_| CoreError::Lifecycle)
    }

    /// Trusted host cancellation intent. Actual worker delivery is separate.
    #[allow(dead_code)]
    fn request_generation_cancel(&mut self, id: &str) -> Result<bool, CoreError> {
        self.generations
            .get_mut(id)
            .ok_or(CoreError::Lifecycle)?
            .chat
            .request_cancel()
            .map_err(CoreError::Chat)
    }

    /// Trusted host resubscription; external callers require policy authorization.
    #[allow(dead_code)]
    fn generation_snapshot(&self, id: &str) -> Result<drm_contracts::dto::Snapshot, CoreError> {
        self.generations
            .get(id)
            .ok_or(CoreError::Lifecycle)?
            .chat
            .snapshot()
            .map_err(CoreError::Chat)
    }

    /// Authorize a live snapshot using the same scope as historical reads.
    #[allow(dead_code)]
    fn authorized_generation_snapshot(
        &mut self,
        caller: &str,
        request: OperationRequest,
    ) -> Result<drm_contracts::dto::Snapshot, CoreError> {
        let Command::ReadGeneration(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        let id = params.generation_id.clone();
        let revision = self.revision.to_string();
        let Decision::Allowed(auth) = self
            .policy
            .prepare(caller, request.clone(), &revision, Instant::now())
            .map_err(CoreError::Policy)?
        else {
            return Err(CoreError::Unsupported);
        };
        self.policy
            .consume(auth, caller, &request, &revision, Instant::now())
            .map_err(CoreError::Policy)?;
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_generation_owned(caller.to_owned(), id.clone())
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        self.generation_snapshot(&id)
    }

    /// Transport supplies the worker identity from its owned channel, never
    /// from a frame payload. Exited scopes may still have buffered frames.
    #[allow(dead_code)]
    fn verify_worker_generation(&self, worker: WorkerId, id: &str) -> Result<(), CoreError> {
        match self.generations.get(id) {
            Some(active) if active.worker == Some(worker) => Ok(()),
            _ => Err(CoreError::Lifecycle),
        }
    }

    #[allow(dead_code)]
    fn accept_worker_delta(
        &mut self,
        worker: WorkerId,
        delta: drm_contracts::dto::Delta,
    ) -> Result<(), CoreError> {
        self.verify_worker_generation(worker, &delta.generation_id)?;
        self.accept_generation_delta(delta)
    }

    #[allow(dead_code)]
    fn accept_worker_terminal(
        &mut self,
        worker: WorkerId,
        id: &str,
        epoch: &str,
        through: drm_contracts::Sequence,
        state: drm_contracts::GenerationState,
    ) -> Result<(), CoreError> {
        self.verify_worker_generation(worker, id)?;
        self.accept_generation_terminal(id, epoch, through, state)
    }

    /// Trusted worker frame path; the coordinator checks generation and epoch.
    #[allow(dead_code)]
    fn accept_generation_delta(
        &mut self,
        delta: drm_contracts::dto::Delta,
    ) -> Result<(), CoreError> {
        self.generations
            .get_mut(&delta.generation_id)
            .ok_or(CoreError::Lifecycle)?
            .chat
            .accept_delta(delta)
            .map_err(CoreError::Chat)
    }

    /// Trusted worker terminal path. Resource release still requires scope exit.
    #[allow(dead_code)]
    fn accept_generation_terminal(
        &mut self,
        id: &str,
        epoch: &str,
        through: drm_contracts::Sequence,
        state: drm_contracts::GenerationState,
    ) -> Result<(), CoreError> {
        self.generations
            .get_mut(id)
            .ok_or(CoreError::Lifecycle)?
            .chat
            .accept_terminal(id, epoch, through, state)
            .map_err(CoreError::Chat)
    }

    /// Internal worker-scope exit path. Retain the reservation on uncertain
    /// storage outcomes; only release after a durable terminal is confirmed.
    #[allow(dead_code)]
    fn finish_generation_after_scope_exit(&mut self, id: &str) -> Result<(), CoreError> {
        let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
        if active.worker.is_some() && !active.scope_exited {
            return Err(CoreError::WorkersActive);
        }
        if active.transport.is_some()
            || active.closing_transport.is_some()
            || active.drmf.is_some()
            || !active.drmf_closing.is_empty()
            || active.drmf_closing_writer.is_some()
        {
            return Err(CoreError::WorkersActive);
        }
        let snapshot = active.chat.snapshot().map_err(CoreError::Chat)?;
        if matches!(
            snapshot.status,
            drm_contracts::GenerationState::Created
                | drm_contracts::GenerationState::Streaming
                | drm_contracts::GenerationState::Stopping
        ) {
            active
                .chat
                .interrupt_after_scope_exit()
                .map_err(CoreError::Chat)?;
        }
        self.generations.remove(id);
        Ok(())
    }

    /// Trusted host configuration, not an externally exposed command.
    pub fn configure_grant(
        &mut self,
        caller: &str,
        action: Action,
        scope: Scope,
        grant: Option<Grant>,
    ) -> Result<(), CoreError> {
        self.policy
            .set_scoped_grant(caller, action, scope, grant)
            .map_err(CoreError::Policy)
    }

    /// Internal host entry point. The future IPC adapter MUST authenticate caller,
    /// bound the deserialized payload and run this synchronous path off UI thread.
    /// No inference, model registration, loading or settings mutation is enabled.
    pub fn submit(
        &mut self,
        caller: &str,
        request: OperationRequest,
    ) -> Result<CoreReply, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        if !matches!(
            request.request,
            Command::GetStatus
                | Command::HardwareSnapshot
                | Command::CreateSession(_)
                | Command::ReadGeneration(_)
                | Command::ReadHistory(_)
                | Command::CancelGeneration(_)
        ) {
            return Err(CoreError::Unsupported);
        }
        let revision = self.revision.to_string();
        match self
            .policy
            .prepare(caller, request, &revision, Instant::now())
            .map_err(CoreError::Policy)?
        {
            Decision::Allowed(auth) => self.execute(caller, auth),
            Decision::ConfirmationRequired(id) => Ok(CoreReply::ConfirmationRequired(id)),
        }
    }

    /// Trusted host identity, never supplied by IPC.
    pub fn process_principal() -> Result<String, CoreError> {
        drm_platform::current_process_principal()
            .map(|principal| principal.as_str().to_owned())
            .map_err(|_| CoreError::Policy(PolicyError::Denied))
    }

    /// Return only durable sessions owned by the authenticated OS principal.
    pub fn list_process_sessions(&self) -> Result<Vec<String>, CoreError> {
        let caller = Self::process_principal()?;
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .list_sessions_owned(caller)
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)
    }

    /// Local history authorization is scoped to one request and one OS account.
    pub fn submit_process_history(
        &mut self,
        request: OperationRequest,
    ) -> Result<CoreReply, CoreError> {
        let caller = Self::process_principal()?;
        let Command::ReadHistory(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        let scope = Scope::Resource(params.session_id.clone());
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_history_owned(caller.clone(), params.session_id.clone(), 1)
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        self.configure_grant(
            &caller,
            Action::ReadHistory,
            scope.clone(),
            Some(Grant::Allow),
        )?;
        let result = self.submit(&caller, request);
        self.configure_grant(&caller, Action::ReadHistory, scope, None)?;
        result
    }

    /// Read one durable generation for the authenticated local account.
    pub fn submit_process_generation(
        &mut self,
        request: OperationRequest,
    ) -> Result<CoreReply, CoreError> {
        let caller = Self::process_principal()?;
        let Command::ReadGeneration(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        let scope = Scope::Resource(params.generation_id.clone());
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_generation_owned(caller.clone(), params.generation_id.clone())
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        self.configure_grant(
            &caller,
            Action::ReadGeneration,
            scope.clone(),
            Some(Grant::Allow),
        )?;
        let result = self.submit(&caller, request);
        self.configure_grant(&caller, Action::ReadGeneration, scope, None)?;
        result
    }

    /// Trusted user-confirmation path; challenge ID is not a bearer credential.
    pub fn confirm(
        &mut self,
        caller: &str,
        challenge: ChallengeId,
        approve: bool,
    ) -> Result<CoreReply, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        let revision = self.revision.to_string();
        match self
            .policy
            .confirm(caller, challenge, approve, &revision, Instant::now())
            .map_err(CoreError::Policy)?
        {
            Some(auth) => self.execute(caller, auth),
            None => Ok(CoreReply::Rejected),
        }
    }

    fn execute(&mut self, caller: &str, auth: Authorization) -> Result<CoreReply, CoreError> {
        let request = auth.request().clone();
        self.policy
            .consume(
                auth,
                caller,
                &request,
                &self.revision.to_string(),
                Instant::now(),
            )
            .map_err(CoreError::Policy)?;
        let result = match request.request {
            Command::GetStatus => CoreResult::Status(self.status()),
            Command::HardwareSnapshot => CoreResult::Hardware(Box::new(self.hardware_snapshot()?)),
            Command::CreateSession(p) => {
                let storage = self.storage.as_ref().ok_or(CoreError::Storage)?;
                let receipt = storage
                    .submit(Write::CreateSessionOnce {
                        caller_id: caller.to_owned(),
                        operation_id: request.operation_id,
                        id: p.session_id.clone(),
                    })
                    .map_err(CoreError::StorageFailure)?
                    .recv()
                    .map_err(|_| CoreError::Storage)?
                    .map_err(CoreError::StorageFailure)?;
                let replay = match receipt {
                    Receipt::Committed => false,
                    Receipt::ExistingOperation { state } if state == "succeeded" => true,
                    _ => return Err(CoreError::Storage),
                };
                CoreResult::SessionCreated {
                    session_id: p.session_id,
                    replay,
                }
            }
            Command::ReadGeneration(p) => {
                let record = self
                    .storage
                    .as_ref()
                    .ok_or(CoreError::Storage)?
                    .query_generation_owned(caller.to_owned(), p.generation_id)
                    .map_err(CoreError::StorageFailure)?
                    .recv()
                    .map_err(|_| CoreError::Storage)?
                    .map_err(CoreError::StorageFailure)?;
                CoreResult::HistoricalGeneration(Box::new(record))
            }
            Command::CancelGeneration(_) => {
                // No authenticated/admitted generation or owned worker is wired
                // to this Core yet. Never report a synthetic cancellation.
                return Err(CoreError::Unsupported);
            }
            Command::ReadHistory(p) => {
                let entries = self
                    .storage
                    .as_ref()
                    .ok_or(CoreError::Storage)?
                    .query_history_after_owned(caller.to_owned(), p.session_id, p.limit, p.after)
                    .map_err(CoreError::StorageFailure)?
                    .recv()
                    .map_err(|_| CoreError::Storage)?
                    .map_err(CoreError::StorageFailure)?;
                CoreResult::History(entries)
            }
            _ => return Err(CoreError::Unsupported),
        };
        Ok(CoreReply::Completed(result))
    }

    /// No destruction of live worker handles during normal shutdown. Storage join is
    /// synchronous and must run off the UI thread; hard I/O timeout not claimed.
    pub fn shutdown(&mut self) -> Result<(), CoreError> {
        if !self.workers.is_empty()
            || !self.generations.is_empty()
            || !self.llm_quarantine.is_empty()
        {
            return Err(CoreError::WorkersActive);
        }
        let next = self.next_revision()?;
        if let Some(storage) = self.storage.take() {
            match Arc::try_unwrap(storage) {
                Ok(worker) => worker.shutdown().map_err(|_| CoreError::Storage)?,
                Err(shared) => {
                    self.storage = Some(shared);
                    return Err(CoreError::WorkersActive);
                }
            }
        }
        self.runtime.shutdown().map_err(|_| CoreError::Lifecycle)?;
        self.revision = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drm_contracts::dto::{CreateSessionParams, GenerateParams, ReadHistoryParams};
    use std::collections::BTreeMap;

    fn core() -> Core {
        Core::new(Budget {
            ram_bytes: 1024,
            vram_bytes: BTreeMap::new(),
        })
        .unwrap()
    }

    fn request(command: Command) -> OperationRequest {
        OperationRequest {
            contract_version: "0.2".into(),
            operation_id: "op".into(),
            request: command,
        }
    }

    #[test]
    fn boot_does_not_activate_storage_or_model() {
        let mut c = core();
        c.start().unwrap();
        assert!(!c.storage_active());
        assert_eq!(c.active_generations(), 0);
        assert!(!c.status().model_required);
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        c.shutdown().unwrap();
        assert_eq!(c.status().state, RuntimeState::Stopped);
    }

    #[test]
    fn explicit_storage_lifecycle() {
        let mut c = core();
        assert_eq!(
            c.activate_storage(PathBuf::from(":memory:")),
            Err(CoreError::Lifecycle)
        );
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        assert!(c.storage_active());
        assert_eq!(
            c.activate_storage(PathBuf::from(":memory:")),
            Err(CoreError::Lifecycle)
        );
        c.shutdown().unwrap();
        assert!(!c.storage_active());
    }

    #[test]
    fn shutdown_preserves_storage_while_generation_holds_handle() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        let held = Arc::clone(c.storage.as_ref().unwrap());
        assert_eq!(c.shutdown(), Err(CoreError::WorkersActive));
        assert!(c.storage_active());
        assert_eq!(c.status().state, RuntimeState::Ready);
        drop(held);
        c.shutdown().unwrap();
        assert!(!c.storage_active());
    }

    #[test]
    fn policy_and_durable_effect_are_connected() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        let create = || {
            request(Command::CreateSession(CreateSessionParams {
                session_id: "s".into(),
            }))
        };
        assert!(matches!(
            c.submit("a", create()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        c.configure_grant(
            "a",
            Action::CreateSession,
            Scope::Resource("s".into()),
            Some(Grant::Confirm),
        )
        .unwrap();
        let CoreReply::ConfirmationRequired(challenge) = c.submit("a", create()).unwrap() else {
            panic!("expected confirmation")
        };
        assert!(matches!(
            c.confirm("b", challenge, true),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        assert!(matches!(
            c.confirm("a", challenge, true),
            Ok(CoreReply::Completed(CoreResult::SessionCreated {
                replay: false,
                ..
            }))
        ));
        let CoreReply::ConfirmationRequired(challenge) = c.submit("a", create()).unwrap() else {
            panic!("expected confirmation")
        };
        assert!(matches!(
            c.confirm("a", challenge, true),
            Ok(CoreReply::Completed(CoreResult::SessionCreated {
                replay: true,
                ..
            }))
        ));
        c.shutdown().unwrap();
    }

    #[test]
    fn read_history_flows_through_policy_and_storage() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.configure_grant(
            "a",
            Action::CreateSession,
            Scope::Resource("s".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        c.configure_grant(
            "a",
            Action::ReadHistory,
            Scope::Resource("s".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        let create = || {
            request(Command::CreateSession(CreateSessionParams {
                session_id: "s".into(),
            }))
        };
        assert!(matches!(
            c.submit("a", create()),
            Ok(CoreReply::Completed(CoreResult::SessionCreated { .. }))
        ));
        let history = || {
            request(Command::ReadHistory(ReadHistoryParams {
                session_id: "s".into(),
                limit: 100,
                after: None,
            }))
        };
        assert!(matches!(
            c.submit("b", history()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        assert!(matches!(
            c.submit("a", history()),
            Ok(CoreReply::Completed(CoreResult::History(entries))) if entries.is_empty()
        ));
        let other = || {
            request(Command::ReadHistory(ReadHistoryParams {
                session_id: "other".into(),
                limit: 100,
                after: None,
            }))
        };
        assert!(matches!(
            c.submit("a", other()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        c.shutdown().unwrap();
    }

    #[test]
    fn generation_admission_reserves_and_releases_resources() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        let db = c.storage.as_ref().unwrap();
        db.submit(Write::CreateSessionOnce {
            caller_id: "a".into(),
            operation_id: "test-session".into(),
            id: "s".into(),
        })
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
        let admit = |c: &mut Core, id: &str, session: &str, ram_bytes| {
            c.admit_generation(
                id.into(),
                session.into(),
                "epoch".into(),
                "prompt".into(),
                "profile".into(),
                drm_resources::Request {
                    ram_bytes,
                    gpu: None,
                },
            )
        };
        assert_eq!(admit(&mut c, "g", "s", 2048), Err(CoreError::Resources));
        assert!(admit(&mut c, "bad", "missing", 512).is_err());
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        admit(&mut c, "g", "s", 768).unwrap();
        assert_eq!(c.active_generations(), 1);
        assert_eq!(admit(&mut c, "g", "s", 1), Err(CoreError::Lifecycle));
        assert_eq!(admit(&mut c, "other", "s", 512), Err(CoreError::Resources));
        assert_eq!(c.shutdown(), Err(CoreError::WorkersActive));
        c.accept_generation_delta(drm_contracts::dto::Delta {
            generation_id: "g".into(),
            stream_epoch: "epoch".into(),
            seq: "1".parse().unwrap(),
            append_utf8: "prefix".into(),
        })
        .unwrap();
        assert!(c.request_generation_cancel("g").unwrap());
        assert!(!c.request_generation_cancel("g").unwrap());
        let read = || {
            request(Command::ReadGeneration(
                drm_contracts::dto::ReadGenerationParams {
                    generation_id: "g".into(),
                },
            ))
        };
        assert!(matches!(
            c.authorized_generation_snapshot("a", read()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        c.configure_grant(
            "a",
            Action::ReadGeneration,
            Scope::Resource("g".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        let snapshot = c.authorized_generation_snapshot("a", read()).unwrap();
        assert_eq!(snapshot.text, "prefix");
        assert_eq!(snapshot.status, drm_contracts::GenerationState::Stopping);
        c.finish_generation_after_scope_exit("g").unwrap();
        let stored = c
            .storage
            .as_ref()
            .unwrap()
            .query_generation_owned("a".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(stored.state, drm_contracts::GenerationState::Interrupted);
        assert_eq!(stored.text, "prefix");
        assert_eq!(c.active_generations(), 0);
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        c.shutdown().unwrap();
    }

    #[test]
    fn generation_authorization_precedes_durable_admission() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        let revision = c.revision.to_string();
        let generate = || {
            request(Command::Generate(GenerateParams {
                session_id: "s".into(),
                instance_id: "i".into(),
                input: "test".into(),
                expected_revision: revision.clone(),
                profile_id: "p".into(),
            }))
        };
        let mut launch = GenerationLaunch {
            generation_id: "g".into(),
            epoch: "e".into(),
            instance_id: "i".into(),
            profile_id: "p".into(),
            profile_snapshot: "profile".into(),
            resources: drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        };
        assert!(matches!(
            c.authorize_generation("a", generate(), &launch),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        assert_eq!(c.active_generations(), 0);
        c.configure_grant(
            "a",
            Action::Generate,
            Scope::Resource("s".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        launch.profile_id = "wrong".into();
        assert_eq!(
            c.authorize_generation("a", generate(), &launch),
            Err(CoreError::Configuration)
        );
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        launch.profile_id = "p".into();
        c.authorize_generation("a", generate(), &launch).unwrap();
        assert_eq!(c.active_generations(), 1);
        assert_eq!(c.resource_snapshot().unwrap().reservations, 1);
        assert!(c.authorize_generation("a", generate(), &launch).is_err());
        assert_eq!(c.resource_snapshot().unwrap().reservations, 1);
        c.finish_generation_after_scope_exit("g").unwrap();
        c.shutdown().unwrap();
    }

    #[test]
    fn bound_worker_must_exit_before_generation_release() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        #[cfg(windows)]
        let child = std::process::Command::new("cmd")
            .args(["/C", "exit", "0"])
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = std::process::Command::new("sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        let worker = c
            .bind_generation_worker("g", child, Instant::now())
            .unwrap();
        assert_eq!(
            c.verify_worker_generation(worker, "other"),
            Err(CoreError::Lifecycle)
        );
        assert_eq!(c.verify_worker_generation(worker, "g"), Ok(()));
        assert_eq!(
            c.finish_generation_after_scope_exit("g"),
            Err(CoreError::WorkersActive)
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        while !c.workers.is_empty() {
            assert!(Instant::now() < deadline);
            c.poll_generation_workers(Instant::now());
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(c.resource_snapshot().unwrap().reservations, 1);
        // An exited scope can still have buffered, authenticated frames.
        // Late cancellation must not seal them or invent a terminal outcome.
        assert_eq!(c.stop_generation_worker("g", Instant::now()), Ok(None));
        c.accept_worker_delta(
            worker,
            drm_contracts::dto::Delta {
                generation_id: "g".into(),
                stream_epoch: "e".into(),
                seq: "1".parse().unwrap(),
                append_utf8: "drained".into(),
            },
        )
        .unwrap();
        c.accept_worker_terminal(
            worker,
            "g",
            "e",
            "1".parse().unwrap(),
            drm_contracts::GenerationState::Completed,
        )
        .unwrap();
        c.finish_generation_after_scope_exit("g").unwrap();
        assert_eq!(
            c.verify_worker_generation(worker, "g"),
            Err(CoreError::Lifecycle)
        );
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        c.shutdown().unwrap();
    }

    #[test]
    fn piped_worker_drains_and_releases_generation() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        #[cfg(windows)]
        let mut command = {
            let mut command = std::process::Command::new("cmd");
            command.args([
                "/C",
                "echo delta\tg\te\t1\t68690a&echo terminal\tg\te\t1\tcompleted",
            ]);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = std::process::Command::new("sh");
            command.args([
                "-c",
                "printf 'delta\\tg\\te\\t1\\t68690a\\nterminal\\tg\\te\\t1\\tcompleted\\n'",
            ]);
            command
        };
        let child = command
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        c.bind_piped_generation_worker("g", child, Instant::now())
            .unwrap();
        let worker = c.generations.get("g").unwrap().worker.unwrap();
        assert_eq!(
            c.accept_drmf_frame(
                worker,
                "g",
                "e",
                7,
                drm_llm::protocol::Frame::Text {
                    generation_id: 8,
                    sequence: 1,
                    text: "foreign".into(),
                },
            ),
            Err(CoreError::Configuration)
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        while c.generations.contains_key("g") {
            assert!(Instant::now() < deadline);
            c.service_workers(Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        let stored = c
            .storage
            .as_ref()
            .unwrap()
            .query_generation_owned("a".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(stored.state, drm_contracts::GenerationState::Completed);
        assert_eq!(stored.text, "hi\n");
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        c.shutdown().unwrap();
    }

    #[test]
    fn drmf_generate_requires_hello_ack_and_is_one_shot() {
        use drm_llm::protocol::{Control, Frame};
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        #[cfg(windows)]
        let child = std::process::Command::new("cmd")
            .args(["/C", "exit 0"])
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = std::process::Command::new("sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        let worker = c
            .bind_generation_worker("g", child, Instant::now())
            .unwrap();
        // An admitted generation cannot borrow channels for another epoch,
        // even if the worker identity and build are otherwise trusted.
        assert_eq!(
            c.bind_drmf_channels(
                "g",
                "wrong-epoch".into(),
                7,
                "trusted".into(),
                "prompt".into(),
                std::io::empty(),
                std::io::empty(),
                std::io::sink(),
            ),
            Err(CoreError::Configuration)
        );
        assert!(!c.generations["g"].drmf_bound);
        c.bind_drmf_channels(
            "g",
            "e".into(),
            7,
            "trusted".into(),
            "prompt".into(),
            std::io::Cursor::new(Vec::<u8>::new()),
            std::io::Cursor::new(Vec::<u8>::new()),
            std::io::sink(),
        )
        .unwrap();
        assert_eq!(
            c.dispatch_drmf_generate("g", worker, "prompt".into(), 4),
            Err(CoreError::Lifecycle)
        );
        assert_eq!(
            c.accept_drmf_frame(
                worker,
                "g",
                "e",
                7,
                Frame::Text {
                    generation_id: 7,
                    sequence: 1,
                    text: "early".into(),
                },
            ),
            Err(CoreError::Lifecycle)
        );
        c.accept_drmf_frame(
            worker,
            "g",
            "e",
            7,
            Frame::Control(Control::HelloAck {
                version: drm_llm::protocol::VERSION,
                build_id: "trusted".into(),
                capabilities: vec![
                    drm_llm::protocol::Capability::Generate,
                    drm_llm::protocol::Capability::Cancel,
                ],
            }),
        )
        .unwrap();
        assert_eq!(
            c.dispatch_drmf_generate("g", worker, "prompt".into(), 4),
            Ok(())
        );
        assert_eq!(
            c.dispatch_drmf_generate("g", worker, "prompt".into(), 4),
            Err(CoreError::Configuration)
        );
        // The trusted cancellation path revokes negotiated readiness and
        // dispatch while the worker remains under the supervisor.
        assert_eq!(
            c.stop_generation_worker("g", Instant::now()),
            Ok(Some(WorkerEvent::SendCancel(worker)))
        );
        assert!(!c.generations["g"]
            .drmf
            .as_ref()
            .unwrap()
            .gate
            .is_negotiated());
        assert_eq!(
            c.dispatch_drmf_generate("g", worker, "prompt".into(), 4),
            Err(CoreError::Lifecycle)
        );
        assert_eq!(c.stop_generation_worker("g", Instant::now()), Ok(None));
    }

    #[test]
    fn drmf_wrong_build_cannot_admit_generate() {
        use drm_llm::protocol::{Control, Frame};
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        #[cfg(windows)]
        let child = std::process::Command::new("cmd")
            .args(["/C", "exit 0"])
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = std::process::Command::new("sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        let worker = c
            .bind_generation_worker("g", child, Instant::now())
            .unwrap();
        c.bind_drmf_channels(
            "g",
            "e".into(),
            7,
            "trusted".into(),
            "prompt".into(),
            std::io::Cursor::new(Vec::<u8>::new()),
            std::io::Cursor::new(Vec::<u8>::new()),
            std::io::sink(),
        )
        .unwrap();
        assert_eq!(
            c.accept_drmf_frame(
                worker,
                "g",
                "e",
                7,
                Frame::Control(Control::HelloAck {
                    version: drm_llm::protocol::VERSION,
                    build_id: "untrusted".into(),
                    capabilities: vec![
                        drm_llm::protocol::Capability::Generate,
                        drm_llm::protocol::Capability::Cancel,
                    ],
                }),
            ),
            Err(CoreError::Configuration)
        );
        assert_eq!(
            c.dispatch_drmf_generate("g", worker, "prompt".into(), 4),
            Err(CoreError::Lifecycle)
        );
        // Even a late, otherwise valid HelloAck must not unlock an already
        // cancelled generation. Retain the resource reservation until exit.
        assert_eq!(
            c.stop_generation_worker("g", Instant::now()),
            Ok(Some(WorkerEvent::SendCancel(worker)))
        );
        assert_eq!(
            c.accept_drmf_frame(
                worker,
                "g",
                "e",
                7,
                Frame::Control(Control::HelloAck {
                    version: drm_llm::protocol::VERSION,
                    build_id: "trusted".into(),
                    capabilities: vec![
                        drm_llm::protocol::Capability::Generate,
                        drm_llm::protocol::Capability::Cancel,
                    ],
                }),
            ),
            Err(CoreError::Configuration)
        );
        assert_eq!(
            c.dispatch_drmf_generate("g", worker, "prompt".into(), 4),
            Err(CoreError::Lifecycle)
        );
        assert_eq!(c.resource_snapshot().unwrap().reservations, 1);
    }

    // In-memory IPC endpoints keep EOF and worker responses under test control.
    struct DrmfTestReader {
        rx: std::sync::mpsc::Receiver<Vec<u8>>,
        current: std::io::Cursor<Vec<u8>>,
    }

    impl std::io::Read for DrmfTestReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            loop {
                let n = std::io::Read::read(&mut self.current, buf)?;
                if n != 0 {
                    return Ok(n);
                }
                match self.rx.recv_timeout(Duration::from_secs(10)) {
                    Ok(bytes) => self.current = std::io::Cursor::new(bytes),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Ok(0),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        return Err(std::io::ErrorKind::TimedOut.into());
                    }
                }
            }
        }
    }

    fn drmf_test_pipe() -> (std::sync::mpsc::Sender<Vec<u8>>, DrmfTestReader) {
        let (tx, rx) = std::sync::mpsc::channel();
        (
            tx,
            DrmfTestReader {
                rx,
                current: std::io::Cursor::new(Vec::new()),
            },
        )
    }

    struct DrmfTestWriter(std::sync::mpsc::Sender<Vec<u8>>);

    impl std::io::Write for DrmfTestWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0
                .send(buf.to_vec())
                .map_err(|_| std::io::ErrorKind::BrokenPipe)?;
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn bind_completed_drmf_fixture(c: &mut Core, worker: WorkerId) -> DrmfTestReader {
        bind_completed_drmf_fixture_with_count(c, worker, 1)
    }

    fn bind_completed_drmf_fixture_with_count(
        c: &mut Core,
        worker: WorkerId,
        count: u64,
    ) -> DrmfTestReader {
        use drm_llm::protocol::{read_frame, write_frame, Channel, Control, Frame, TerminalState};
        let (control_tx, control_rx) = drmf_test_pipe();
        let (text_tx, text_rx) = drmf_test_pipe();
        let (out_tx, mut out_rx) = drmf_test_pipe();
        c.bind_drmf_channels(
            "g",
            "e".into(),
            7,
            "trusted".into(),
            "prompt".into(),
            control_rx,
            text_rx,
            DrmfTestWriter(out_tx),
        )
        .unwrap();
        assert!(matches!(
            read_frame(&mut out_rx, Channel::Control).unwrap(),
            Some(Frame::Control(Control::Hello { .. }))
        ));
        let mut ack = Vec::new();
        write_frame(
            &mut ack,
            Channel::Control,
            &Frame::Control(Control::HelloAck {
                version: drm_llm::protocol::VERSION,
                build_id: "trusted".into(),
                capabilities: vec![
                    drm_llm::protocol::Capability::Generate,
                    drm_llm::protocol::Capability::Cancel,
                ],
            }),
        )
        .unwrap();
        control_tx.send(ack).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !c.generations["g"]
            .drmf
            .as_ref()
            .unwrap()
            .gate
            .is_negotiated()
        {
            assert!(Instant::now() < deadline);
            c.service_workers(Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        let max_new_tokens = u32::try_from(count.max(4)).unwrap();
        c.dispatch_drmf_generate("g", worker, "prompt".into(), max_new_tokens)
            .unwrap();
        assert_eq!(
            read_frame(&mut out_rx, Channel::Control).unwrap(),
            Some(Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: "prompt".into(),
                max_new_tokens,
            }))
        );
        let mut control = Vec::new();
        let mut text = Vec::new();
        write_frame(
            &mut control,
            Channel::Control,
            &Frame::Control(Control::Terminal {
                generation_id: 7,
                through_sequence: count,
                state: TerminalState::Completed,
            }),
        )
        .unwrap();
        for sequence in 1..=count {
            write_frame(
                &mut text,
                Channel::Text,
                &Frame::Text {
                    generation_id: 7,
                    sequence,
                    text: "hi\n".into(),
                },
            )
            .unwrap();
        }
        text_tx.send(text).unwrap();
        control_tx.send(control).unwrap();
        drop(text_tx);
        drop(control_tx);
        out_rx
    }

    #[test]
    fn drmf_service_drains_owned_worker_and_releases_resources() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        #[cfg(windows)]
        let child = std::process::Command::new("ping.exe")
            .args(["-n", "31", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let worker = c
            .bind_generation_worker("g", child, Instant::now())
            .unwrap();
        let mut outgoing = bind_completed_drmf_fixture(&mut c, worker);
        assert_eq!(c.resource_snapshot().unwrap().reservations, 1);
        let deadline = Instant::now() + Duration::from_secs(10);
        while c.generations.contains_key("g") {
            assert!(Instant::now() < deadline);
            c.service_workers(Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        let stored = c
            .storage
            .as_ref()
            .unwrap()
            .query_generation_owned("a".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(stored.state, drm_contracts::GenerationState::Completed);
        assert_eq!(stored.text, "hi\n");
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        assert_eq!(
            drm_llm::protocol::read_frame(&mut outgoing, drm_llm::protocol::Channel::Control)
                .unwrap(),
            None
        );
        c.shutdown().unwrap();
    }

    #[test]
    fn drmf_multiple_queue_batches_preserve_completed_history() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        #[cfg(windows)]
        let child = std::process::Command::new("ping.exe")
            .args(["-n", "31", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let worker = c
            .bind_generation_worker("g", child, Instant::now())
            .unwrap();
        // Twelve frames exceed both the eight-item queue and one poll batch.
        let mut outgoing = bind_completed_drmf_fixture_with_count(&mut c, worker, 12);
        let deadline = Instant::now() + Duration::from_secs(10);
        while c.generations.contains_key("g") {
            assert!(Instant::now() < deadline);
            c.service_workers(Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        let stored = c
            .storage
            .as_ref()
            .unwrap()
            .query_generation_owned("a".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(stored.state, drm_contracts::GenerationState::Completed);
        assert_eq!(stored.text, "hi\n".repeat(12));
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        assert_eq!(
            drm_llm::protocol::read_frame(&mut outgoing, drm_llm::protocol::Channel::Control)
                .unwrap(),
            None
        );
        c.shutdown().unwrap();
    }

    #[test]
    fn core_drop_reaps_worker_and_releases_real_reservation() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Reservation>();
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        let governor = Arc::clone(&c.resources);
        #[cfg(windows)]
        let mut child = std::process::Command::new("ping.exe")
            .args(["-n", "31", "127.0.0.1"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        assert!(child.try_wait().unwrap().is_none());
        let mut stdout = child.stdout.take().unwrap();
        let (closed_tx, closed_rx) = std::sync::mpsc::channel();
        let reader = std::thread::spawn(move || {
            let result = std::io::copy(&mut stdout, &mut std::io::sink());
            let _ = closed_tx.send(result);
        });
        c.bind_generation_worker("g", child, Instant::now())
            .unwrap();
        assert_eq!(governor.snapshot().unwrap().reservations, 1);
        let before_drop = Instant::now();
        drop(c);
        assert!(before_drop.elapsed() < Duration::from_secs(2));
        closed_rx
            .recv_timeout(Duration::from_secs(15))
            .unwrap()
            .unwrap();
        reader.join().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        while governor.snapshot().unwrap().reservations != 0 {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn drmf_early_eof_retains_worker_until_scope_exit() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        #[cfg(windows)]
        let child = std::process::Command::new("ping.exe")
            .args(["-n", "31", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let worker = c
            .bind_generation_worker("g", child, Instant::now())
            .unwrap();
        let mut outgoing = bind_completed_drmf_fixture(&mut c, worker);
        assert_eq!(c.resource_snapshot().unwrap().reservations, 1);
        let deadline = Instant::now() + Duration::from_secs(10);
        while c.generations.contains_key("g") {
            assert!(Instant::now() < deadline);
            c.service_workers(Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        let stored = c
            .storage
            .as_ref()
            .unwrap()
            .query_generation_owned("a".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(stored.state, drm_contracts::GenerationState::Completed);
        assert_eq!(stored.text, "hi\n");
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        assert_eq!(
            drm_llm::protocol::read_frame(&mut outgoing, drm_llm::protocol::Channel::Control)
                .unwrap(),
            None
        );
        c.shutdown().unwrap();
    }

    #[test]
    fn drmf_missing_terminal_does_not_claim_success() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.storage
            .as_ref()
            .unwrap()
            .submit(Write::CreateSessionOnce {
                caller_id: "a".into(),
                operation_id: "test-session".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        c.admit_generation(
            "g".into(),
            "s".into(),
            "e".into(),
            "prompt".into(),
            "profile".into(),
            drm_resources::Request {
                ram_bytes: 512,
                gpu: None,
            },
        )
        .unwrap();
        #[cfg(windows)]
        let child = std::process::Command::new("ping.exe")
            .args(["-n", "31", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        #[cfg(not(windows))]
        let child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let worker = c
            .bind_generation_worker("g", child, Instant::now())
            .unwrap();
        use drm_llm::protocol::{read_frame, write_frame, Channel, Control, Frame};
        let (control_tx, control_rx) = drmf_test_pipe();
        let (text_tx, text_rx) = drmf_test_pipe();
        let (out_tx, mut outgoing) = drmf_test_pipe();
        c.bind_drmf_channels(
            "g",
            "e".into(),
            7,
            "trusted".into(),
            "prompt".into(),
            control_rx,
            text_rx,
            DrmfTestWriter(out_tx),
        )
        .unwrap();
        assert!(matches!(
            read_frame(&mut outgoing, Channel::Control).unwrap(),
            Some(Frame::Control(Control::Hello { .. }))
        ));
        let mut ack = Vec::new();
        write_frame(
            &mut ack,
            Channel::Control,
            &Frame::Control(Control::HelloAck {
                version: drm_llm::protocol::VERSION,
                build_id: "trusted".into(),
                capabilities: vec![
                    drm_llm::protocol::Capability::Generate,
                    drm_llm::protocol::Capability::Cancel,
                ],
            }),
        )
        .unwrap();
        control_tx.send(ack).unwrap();
        let ready_deadline = Instant::now() + Duration::from_secs(10);
        while !c.generations["g"]
            .drmf
            .as_ref()
            .unwrap()
            .gate
            .is_negotiated()
        {
            assert!(Instant::now() < ready_deadline);
            c.service_workers(Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        c.dispatch_drmf_generate("g", worker, "prompt".into(), 4)
            .unwrap();
        assert!(matches!(
            read_frame(&mut outgoing, Channel::Control).unwrap(),
            Some(Frame::Control(Control::Generate {
                generation_id: 7,
                ..
            }))
        ));
        let mut fragment = Vec::new();
        write_frame(
            &mut fragment,
            Channel::Text,
            &Frame::Text {
                generation_id: 7,
                sequence: 1,
                text: "partial".into(),
            },
        )
        .unwrap();
        text_tx.send(fragment).unwrap();
        drop(text_tx);
        drop(control_tx);
        assert_eq!(c.resource_snapshot().unwrap().reservations, 1);
        let deadline = Instant::now() + Duration::from_secs(10);
        while c.generations.contains_key("g") {
            assert!(Instant::now() < deadline);
            c.service_workers(Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        let stored = c
            .storage
            .as_ref()
            .unwrap()
            .query_generation_owned("a".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(stored.state, drm_contracts::GenerationState::Interrupted);
        assert_eq!(stored.text, "partial");
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        assert_eq!(
            drm_llm::protocol::read_frame(&mut outgoing, drm_llm::protocol::Channel::Control)
                .unwrap(),
            None
        );
        c.shutdown().unwrap();
    }

    #[test]
    fn drmf_channels_reject_unowned_generation() {
        let mut c = core();
        assert_eq!(
            c.bind_drmf_channels(
                "missing",
                "e".into(),
                1,
                "trusted".into(),
                "prompt".into(),
                std::io::empty(),
                std::io::empty(),
                std::io::sink(),
            ),
            Err(CoreError::Lifecycle)
        );
    }

    #[test]
    fn cancellation_is_authorized_but_unavailable_without_owned_generation() {
        use drm_contracts::dto::{CancelGenerationParams, CancellationOutcome};
        let _ = CancellationOutcome::Requested; // Typed outcome is not worker evidence.
        let mut c = core();
        c.start().unwrap();
        let cancel = request(Command::CancelGeneration(CancelGenerationParams {
            session_id: "s".into(),
            generation_id: "g".into(),
            stream_epoch: "e".into(),
        }));
        assert!(matches!(
            c.submit("caller", cancel.clone()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        c.configure_grant(
            "caller",
            Action::CancelGeneration,
            Scope::Resource("s".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        assert!(matches!(
            c.submit("other", cancel.clone()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        assert!(matches!(
            c.submit("caller", cancel.clone()),
            Err(CoreError::Unsupported)
        ));
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        c.shutdown().unwrap();
    }

    #[test]
    fn no_user_generation_before_chat_readiness() {
        let mut c = core();
        c.start().unwrap();
        let generation = request(Command::Generate(GenerateParams {
            session_id: "s".into(),
            instance_id: "i".into(),
            input: "test".into(),
            expected_revision: "r".into(),
            profile_id: "p".into(),
        }));
        assert!(matches!(
            c.submit("a", generation),
            Err(CoreError::Unsupported)
        ));
    }

    #[cfg(windows)]
    #[test]
    fn local_chat_does_not_register_processes_in_core() {
        // S06-01 clarification (issue #236, DECISIONS.md 2026-12-21): local Product
        // First chats are host-owned; Core provides persistence only and must not
        // adopt local processes into WorkerSupervisor or the generations registry.
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        let caller = Core::process_principal().unwrap();
        c.configure_grant(
            &caller,
            Action::CreateSession,
            Scope::Resource("local-session".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        let create = request(Command::CreateSession(CreateSessionParams {
            session_id: "local-session".into(),
        }));
        assert!(matches!(
            c.submit(&caller, create),
            Ok(CoreReply::Completed(CoreResult::SessionCreated { .. }))
        ));
        let chat = c.start_process_local_chat(
            "local-generation".into(),
            "local-session".into(),
            "local-epoch".into(),
            "prompt".into(),
        );
        assert!(chat.is_ok());
        assert!(c.workers.is_empty());
        assert_eq!(c.active_generations(), 0);
        drop(chat);
        c.shutdown().unwrap();
    }
}

pub mod durable_chat;
pub mod llm_session;
