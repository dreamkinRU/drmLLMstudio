//! Internal candidate coordinator; launch trust remains the caller's responsibility.
use drm_llm::protocol::{IncomingChannels, OutgoingControl, TerminalState};
use drm_llm::session::{poll_transport, request_transport_cancel, Session};
use drm_llm::transcript::TranscriptError;
use drm_runtime::worker::{OwnedProcess, WorkerEvent, WorkerId, WorkerSupervisor};
use std::thread::JoinHandle;
use std::time::Instant;

pub struct Coordinator<R: Send + 'static, P: OwnedProcess> {
    workers: WorkerSupervisor<(), P>,
    worker: WorkerId,
    session: Option<Session>,
    incoming: Option<IncomingChannels>,
    outgoing: Option<OutgoingControl>,
    closing: Vec<JoinHandle<()>>,
    closing_writer: Option<drm_llm::protocol::ClosingControl>,
    exited: bool,
    reservation: Option<R>,
}

impl<R: Send + 'static, P: OwnedProcess> Coordinator<R, P> {
    /// Accept an already adopted, dedicated worker and its trusted IPC endpoints.
    pub fn new(
        workers: WorkerSupervisor<(), P>,
        worker: WorkerId,
        session: Session,
        incoming: IncomingChannels,
        outgoing: OutgoingControl,
        reservation: R,
    ) -> Self {
        Self {
            workers,
            worker,
            session: Some(session),
            incoming: Some(incoming),
            outgoing: Some(outgoing),
            closing: Vec::new(),
            closing_writer: None,
            exited: false,
            reservation: Some(reservation),
        }
    }

    pub fn retry_quarantined(
        &mut self,
        now: Instant,
    ) -> Result<(), drm_runtime::worker::WorkerError> {
        self.workers.retry_quarantined(self.worker, now)
    }

    pub fn tick(
        &mut self,
        now: Instant,
    ) -> Option<Result<(TerminalState, String), TranscriptError>> {
        let session = self.session.as_mut()?;
        for event in self.workers.poll(now) {
            match event {
                WorkerEvent::Exited { id, .. } if id == self.worker => self.exited = true,
                WorkerEvent::SendCancel(id) if id == self.worker => {
                    if let Some(outgoing) = &self.outgoing {
                        let _ = request_transport_cancel(session, outgoing);
                    }
                }
                _ => {}
            }
        }
        if let (Some(incoming), Some(outgoing)) = (&self.incoming, &self.outgoing) {
            let fault = poll_transport(session, incoming, outgoing).is_err();
            if fault && !self.exited {
                let _ = self.workers.request_stop(self.worker, now);
            }
            if fault || session.channels_drained() {
                if let Some(incoming) = self.incoming.take() {
                    self.closing.extend(incoming.close());
                }
                if let Some(outgoing) = self.outgoing.take() {
                    self.closing_writer = Some(outgoing.close());
                }
            }
        }
        if let Some(writer) = self.closing_writer.take() {
            match writer.try_join() {
                Ok(Ok(())) => {}
                Ok(Err(_)) => session.transport_failed(),
                Err(pending) => self.closing_writer = Some(pending),
            }
        }
        if !self.exited
            || self.incoming.is_some()
            || self.outgoing.is_some()
            || self.closing_writer.is_some()
        {
            return None;
        }
        if self.closing.iter().any(|handle| !handle.is_finished()) {
            return None;
        }
        for handle in self.closing.drain(..) {
            if handle.join().is_err() {
                session.transport_failed();
            }
        }
        let result = self.session.take()?.finish();
        self.reservation.take();
        Some(result)
    }
}

impl<R: Send + 'static, P: OwnedProcess> Drop for Coordinator<R, P> {
    fn drop(&mut self) {
        if self.reservation.is_none() {
            return;
        }
        let replacement = WorkerSupervisor::new(
            std::time::Duration::from_secs(30),
            std::time::Duration::from_secs(30),
            std::time::Duration::from_secs(5),
        )
        .unwrap();
        let pending = Self {
            workers: std::mem::replace(&mut self.workers, replacement),
            worker: self.worker,
            session: self.session.take(),
            incoming: self.incoming.take(),
            outgoing: self.outgoing.take(),
            closing: std::mem::take(&mut self.closing),
            closing_writer: self.closing_writer.take(),
            exited: self.exited,
            reservation: self.reservation.take(),
        };
        let owned = std::sync::Arc::new(std::sync::Mutex::new(Some(pending)));
        let recovery = owned.clone();
        if std::thread::Builder::new()
            .name("drm-llm-recovery".into())
            .spawn(move || {
                let mut pending = recovery.lock().unwrap().take().unwrap();
                loop {
                    let now = Instant::now();
                    let _ = pending.workers.request_stop(pending.worker, now);
                    let _ = pending.retry_quarantined(now);
                    if pending.tick(now).is_some() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(5));
                }
            })
            .is_err()
        {
            std::process::abort();
        }
    }
}
