//! Internal candidate coordinator; launch trust remains the caller's responsibility.
use drm_llm::protocol::{IncomingChannels, OutgoingControl, ProtocolError, TerminalState};
use drm_llm::session::{poll_transport, request_transport_cancel, Session};
use drm_llm::transcript::TranscriptError;
use drm_runtime::worker::{OwnedProcess, WorkerEvent, WorkerId, WorkerState, WorkerSupervisor};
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

    /// Configure and send Hello on the trusted worker control channel.
    pub fn begin_negotiation(
        &mut self,
        expected_build: String,
        prompt: String,
    ) -> Result<(), ProtocolError> {
        let session = self.session.as_mut().ok_or(ProtocolError::Negotiation)?;
        let hello = session.configure_generation(expected_build, prompt)?;
        let result = self
            .outgoing
            .as_ref()
            .ok_or(ProtocolError::Negotiation)?
            .enqueue(hello)
            .map_err(|_| ProtocolError::Io);
        if result.is_err() {
            session.transport_failed();
        }
        result
    }

    /// Called only after poll_transport accepted the trusted HelloAck.
    pub fn confirm_worker_ready(&mut self) -> Result<(), drm_runtime::worker::WorkerError> {
        if !self.session.as_ref().is_some_and(Session::negotiated) {
            return Err(drm_runtime::worker::WorkerError::InvalidTransition);
        }
        self.workers.ready(self.worker)
    }

    /// Dispatch only after an accepted HelloAck; admission is consumed once.
    pub fn dispatch_generation(
        &mut self,
        prompt: &str,
        max_new_tokens: u32,
        now: Instant,
    ) -> Result<(), ProtocolError> {
        let session = self.session.as_mut().ok_or(ProtocolError::Negotiation)?;
        let outgoing = self.outgoing.as_ref().ok_or(ProtocolError::Negotiation)?;
        // A stopped or exited worker must never receive a late dispatch.
        if self.exited || self.workers.state(self.worker) != Some(WorkerState::Ready) {
            return Err(ProtocolError::Negotiation);
        }
        let control = session.dispatch_generation(prompt, max_new_tokens)?;
        if self.workers.begin_work(self.worker, now).is_err() || outgoing.enqueue(control).is_err()
        {
            session.transport_failed();
            return Err(ProtocolError::Io);
        }
        Ok(())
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
        let mut worker_poll_failed = false;
        for event in self.workers.poll(now) {
            match event {
                WorkerEvent::Exited { id, success, .. } if id == self.worker => {
                    self.exited = true;
                    if !success {
                        session.transport_failed();
                    }
                }
                WorkerEvent::PollFailed(id) if id == self.worker => worker_poll_failed = true,
                WorkerEvent::SendCancel(id) if id == self.worker => {
                    if let Some(outgoing) = &self.outgoing {
                        let _ = request_transport_cancel(session, outgoing);
                    }
                }
                _ => {}
            }
        }
        if worker_poll_failed {
            session.transport_failed();
        }
        if let (Some(incoming), Some(outgoing)) = (&self.incoming, &self.outgoing) {
            let mut fault =
                poll_transport(session, incoming, outgoing).is_err() || worker_poll_failed;
            // The matching HelloAck arrives on already trusted, adopted IPC;
            // binary trust and OS containment remain the launcher's responsibility.
            // Never revive a timed-out, exited, canceled, or drained worker.
            if !fault
                && !self.exited
                && session.negotiated()
                && self.workers.state(self.worker) == Some(WorkerState::Starting)
                && self.workers.ready(self.worker).is_err()
            {
                session.transport_failed();
                fault = true;
            }
            if fault && !self.exited {
                if let Ok(Some(WorkerEvent::SendCancel(id))) =
                    self.workers.request_stop(self.worker, now)
                {
                    if id == self.worker {
                        if let Some(outgoing) = &self.outgoing {
                            let _ = request_transport_cancel(session, outgoing);
                        }
                    }
                }
            }
            // Keep the receiver queues alive after process exit. They may
            // contain terminal/EOF frames not yet seen by this polling tick.
            if fault || session.channels_drained() || self.exited {
                if let Some(incoming) = self.incoming.as_mut() {
                    if let Some(readers) = incoming.take_readers() {
                        self.closing.extend(readers);
                    }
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
        // Readers may still be writing into bounded queues, so continue to
        // drain while waiting for them rather than blocking on a full queue.
        if self.outgoing.is_none() {
            if let Some(incoming) = &self.incoming {
                if drm_llm::session::poll_incoming(session, incoming).is_err() {
                    session.transport_failed();
                }
            }
        }
        if !self.exited || self.outgoing.is_some() || self.closing_writer.is_some() {
            return None;
        }
        if self.closing.iter().any(|handle| !handle.is_finished()) {
            return None;
        }
        if let Some(incoming) = self.incoming.take() {
            // The producer threads have finished: one final drain observes
            // every frame they successfully enqueued, including EOF.
            if drm_llm::session::poll_incoming(session, &incoming).is_err() {
                session.transport_failed();
            }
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
                let recovered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| loop {
                    let now = Instant::now();
                    if let Ok(Some(WorkerEvent::SendCancel(id))) =
                        pending.workers.request_stop(pending.worker, now)
                    {
                        if id == pending.worker {
                            if let (Some(session), Some(outgoing)) =
                                (&mut pending.session, &pending.outgoing)
                            {
                                let _ = request_transport_cancel(session, outgoing);
                            }
                        }
                    }
                    let _ = pending.retry_quarantined(now);
                    if pending.tick(now).is_some() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(5));
                }));
                if recovered.is_err() {
                    std::process::abort();
                }
            })
            .is_err()
        {
            std::process::abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drm_llm::protocol::{write_frame, Channel, Control, Frame};
    use std::io::{self, Cursor};
    use std::process::ExitStatus;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use std::time::Duration;

    #[derive(Debug)]
    struct Exited;

    impl OwnedProcess for Exited {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            self.wait_for_exit().map(Some)
        }

        fn request_termination(&mut self) -> io::Result<()> {
            Ok(())
        }

        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            #[cfg(unix)]
            use std::os::unix::process::ExitStatusExt;
            #[cfg(windows)]
            use std::os::windows::process::ExitStatusExt;
            Ok(ExitStatus::from_raw(0))
        }
    }

    struct Probe(Arc<AtomicBool>);

    impl Drop for Probe {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn coordinator_rejects_dispatch_before_worker_ack() {
        let now = Instant::now();
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers.adopt_trusted_child(Exited, (), now).unwrap();
        let mut coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(io::empty(), io::empty()),
            OutgoingControl::start(io::sink()),
            (),
        );
        coordinator
            .begin_negotiation("build".into(), "prompt".into())
            .unwrap();
        assert_eq!(
            coordinator.dispatch_generation("prompt", 8, now),
            Err(ProtocolError::Negotiation)
        );
    }

    #[test]
    fn dispatch_before_supervisor_ready_does_not_consume_permit() {
        use drm_llm::protocol::{Capability, VERSION};
        let now = Instant::now();
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers.adopt_trusted_child(Exited, (), now).unwrap();
        let mut coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(io::empty(), io::empty()),
            OutgoingControl::start(io::sink()),
            (),
        );
        coordinator
            .begin_negotiation("build".into(), "prompt".into())
            .unwrap();
        coordinator
            .session
            .as_mut()
            .unwrap()
            .accept(Frame::Control(Control::HelloAck {
                version: VERSION,
                build_id: "build".into(),
                capabilities: vec![Capability::Generate, Capability::Cancel],
            }))
            .unwrap();
        assert_eq!(
            coordinator.dispatch_generation("prompt", 8, now),
            Err(ProtocolError::Negotiation)
        );
        coordinator.confirm_worker_ready().unwrap();
        assert_eq!(coordinator.dispatch_generation("prompt", 8, now), Ok(()));
    }

    /// Reader retains the control pipe after HelloAck so EOF is not
    /// mistaken for an active negotiated worker.
    struct HoldAfterAck {
        data: Cursor<Vec<u8>>,
        release: Arc<AtomicBool>,
    }

    impl io::Read for HoldAfterAck {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let count = io::Read::read(&mut self.data, buf)?;
            if count > 0 {
                return Ok(count);
            }
            while !self.release.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(0)
        }
    }

    #[derive(Debug)]
    struct Live(Arc<AtomicBool>);

    impl OwnedProcess for Live {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            if self.0.load(Ordering::Acquire) {
                self.wait_for_exit().map(Some)
            } else {
                Ok(None)
            }
        }

        fn request_termination(&mut self) -> io::Result<()> {
            self.0.store(true, Ordering::Release);
            Ok(())
        }

        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            #[cfg(unix)]
            use std::os::unix::process::ExitStatusExt;
            #[cfg(windows)]
            use std::os::windows::process::ExitStatusExt;
            Ok(ExitStatus::from_raw(0))
        }
    }

    #[test]
    fn hello_ack_from_ipc_automatically_readies_worker() {
        use drm_llm::protocol::{Capability, VERSION};
        let now = Instant::now();
        let exit = Arc::new(AtomicBool::new(false));
        let release = Arc::new(AtomicBool::new(false));
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(3),
            Duration::from_secs(3),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers
            .adopt_trusted_child(Live(exit.clone()), (), now)
            .unwrap();
        let mut control = Vec::new();
        write_frame(
            &mut control,
            Channel::Control,
            &Frame::Control(Control::HelloAck {
                version: VERSION,
                build_id: "trusted".into(),
                capabilities: vec![Capability::Generate, Capability::Cancel],
            }),
        )
        .unwrap();
        let incoming = IncomingChannels::start(
            HoldAfterAck {
                data: Cursor::new(control),
                release: release.clone(),
            },
            HoldAfterAck {
                data: Cursor::new(Vec::new()),
                release: release.clone(),
            },
        );
        let mut coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            incoming,
            OutgoingControl::start(io::sink()),
            (),
        );
        coordinator
            .begin_negotiation("trusted".into(), "prompt".into())
            .unwrap();
        let deadline = now + Duration::from_secs(2);
        while coordinator.workers.state(worker) == Some(WorkerState::Starting) {
            assert!(Instant::now() < deadline);
            let _ = coordinator.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(coordinator.workers.state(worker), Some(WorkerState::Ready));
        assert_eq!(
            coordinator.dispatch_generation("prompt", 8, Instant::now()),
            Ok(())
        );
        assert_eq!(coordinator.workers.state(worker), Some(WorkerState::Busy));
        release.store(true, Ordering::Release);
        exit.store(true, Ordering::Release);
    }

    #[test]
    fn wrong_build_does_not_promote_worker() {
        use drm_llm::protocol::{Capability, VERSION};
        let now = Instant::now();
        let exit = Arc::new(AtomicBool::new(false));
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(3),
            Duration::from_secs(3),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers
            .adopt_trusted_child(Live(exit.clone()), (), now)
            .unwrap();
        let mut control = Vec::new();
        write_frame(
            &mut control,
            Channel::Control,
            &Frame::Control(Control::HelloAck {
                version: VERSION,
                build_id: "impostor".into(),
                capabilities: vec![Capability::Generate, Capability::Cancel],
            }),
        )
        .unwrap();
        let mut coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(Cursor::new(control), io::empty()),
            OutgoingControl::start(io::sink()),
            (),
        );
        coordinator
            .begin_negotiation("trusted".into(), "prompt".into())
            .unwrap();
        let deadline = now + Duration::from_secs(2);
        while coordinator
            .session
            .as_ref()
            .is_some_and(|s| s.state().is_ok())
        {
            assert!(Instant::now() < deadline);
            let _ = coordinator.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_ne!(coordinator.workers.state(worker), Some(WorkerState::Ready));
        assert_eq!(
            coordinator.dispatch_generation("prompt", 8, Instant::now()),
            Err(ProtocolError::Negotiation)
        );
        exit.store(true, Ordering::Release);
    }

    #[derive(Debug)]
    struct PollBroken(Arc<AtomicBool>);

    impl OwnedProcess for PollBroken {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            if self.0.load(Ordering::Acquire) {
                self.wait_for_exit().map(Some)
            } else {
                Err(io::Error::other("process scope polling unavailable"))
            }
        }

        fn request_termination(&mut self) -> io::Result<()> {
            self.0.store(true, Ordering::Release);
            Ok(())
        }

        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            #[cfg(unix)]
            use std::os::unix::process::ExitStatusExt;
            #[cfg(windows)]
            use std::os::windows::process::ExitStatusExt;
            Ok(ExitStatus::from_raw(0))
        }
    }

    #[test]
    fn supervisor_poll_failure_blocks_hello_ack_promotion() {
        use drm_llm::protocol::{Capability, VERSION};
        let now = Instant::now();
        let exited = Arc::new(AtomicBool::new(false));
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(3),
            Duration::from_secs(3),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers
            .adopt_trusted_child(PollBroken(exited.clone()), (), now)
            .unwrap();
        let mut control = Vec::new();
        write_frame(
            &mut control,
            Channel::Control,
            &Frame::Control(Control::HelloAck {
                version: VERSION,
                build_id: "trusted".into(),
                capabilities: vec![Capability::Generate, Capability::Cancel],
            }),
        )
        .unwrap();
        let mut coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(Cursor::new(control), io::empty()),
            OutgoingControl::start(io::sink()),
            (),
        );
        coordinator
            .begin_negotiation("trusted".into(), "prompt".into())
            .unwrap();
        let _ = coordinator.tick(now);
        assert_ne!(coordinator.workers.state(worker), Some(WorkerState::Ready));
        assert_eq!(
            coordinator.dispatch_generation("prompt", 8, now),
            Err(ProtocolError::Negotiation)
        );
        exited.store(true, Ordering::Release);
    }

    #[test]
    fn abandoned_session_recovers_owned_resources() {
        let released = Arc::new(AtomicBool::new(false));
        let now = Instant::now();
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers.adopt_trusted_child(Exited, (), now).ok().unwrap();
        let coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(io::empty(), io::empty()),
            OutgoingControl::start(io::sink()),
            Probe(released.clone()),
        );
        drop(coordinator);
        let deadline = now + Duration::from_secs(15);
        while !released.load(Ordering::SeqCst) {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn exited_worker_waits_for_stalled_readers_before_releasing_reservation() {
        let released = Arc::new(AtomicBool::new(false));
        let reader_release = Arc::new(AtomicBool::new(false));
        let now = Instant::now();
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers.adopt_trusted_child(Exited, (), now).unwrap();
        let mut coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(
                HoldAfterAck {
                    data: Cursor::new(Vec::new()),
                    release: reader_release.clone(),
                },
                HoldAfterAck {
                    data: Cursor::new(Vec::new()),
                    release: reader_release.clone(),
                },
            ),
            OutgoingControl::start(io::sink()),
            Probe(released.clone()),
        );
        // A dead worker must start teardown instead of retaining the open
        // channel owners indefinitely. No session success is inferred.
        assert_eq!(coordinator.tick(now), None);
        assert!(coordinator.incoming.is_some());
        assert!(coordinator.outgoing.is_none());
        assert!(!released.load(Ordering::SeqCst));
        reader_release.store(true, Ordering::Release);
        let deadline = now + Duration::from_secs(5);
        loop {
            if let Some(result) = coordinator.tick(Instant::now()) {
                assert!(result.is_err());
                assert!(released.load(Ordering::SeqCst));
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[derive(Debug)]
    struct FailedExit;

    impl OwnedProcess for FailedExit {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            self.wait_for_exit().map(Some)
        }

        fn request_termination(&mut self) -> io::Result<()> {
            Ok(())
        }

        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            #[cfg(unix)]
            use std::os::unix::process::ExitStatusExt;
            #[cfg(windows)]
            use std::os::windows::process::ExitStatusExt;
            #[cfg(unix)]
            return Ok(ExitStatus::from_raw(1 << 8));
            #[cfg(windows)]
            return Ok(ExitStatus::from_raw(1));
        }
    }

    #[test]
    fn nonzero_worker_exit_cannot_commit_completed_terminal() {
        let released = Arc::new(AtomicBool::new(false));
        let now = Instant::now();
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers.adopt_trusted_child(FailedExit, (), now).unwrap();
        let mut control = Vec::new();
        write_frame(
            &mut control,
            Channel::Control,
            &Frame::Control(Control::Terminal {
                generation_id: 1,
                through_sequence: 0,
                state: TerminalState::Completed,
            }),
        )
        .unwrap();
        let mut coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(Cursor::new(control), io::empty()),
            OutgoingControl::start(io::sink()),
            Probe(released.clone()),
        );
        let deadline = now + Duration::from_secs(5);
        loop {
            if let Some(result) = coordinator.tick(Instant::now()) {
                assert_eq!(result, Err(TranscriptError::Terminal));
                assert!(released.load(Ordering::SeqCst));
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn completed_session_releases_after_ipc_drain() {
        let released = Arc::new(AtomicBool::new(false));
        let now = Instant::now();
        let mut workers = WorkerSupervisor::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers.adopt_trusted_child(Exited, (), now).ok().unwrap();
        let mut control = Vec::new();
        write_frame(
            &mut control,
            Channel::Control,
            &Frame::Control(Control::Terminal {
                generation_id: 1,
                through_sequence: 0,
                state: TerminalState::Completed,
            }),
        )
        .unwrap();
        let mut coordinator = Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(Cursor::new(control), io::empty()),
            OutgoingControl::start(io::sink()),
            Probe(released.clone()),
        );
        let deadline = now + Duration::from_secs(5);
        loop {
            if let Some(result) = coordinator.tick(Instant::now()) {
                assert_eq!(result, Ok((TerminalState::Completed, String::new())));
                assert!(released.load(Ordering::SeqCst));
                break;
            }
            assert!(!released.load(Ordering::SeqCst));
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

#[cfg(test)]
#[test]
fn recovery_panic_aborts_subprocess() {
    use std::io;
    use std::process::{Command, ExitStatus, Stdio};
    const CHILD: &str = "DRM_RECOVERY_PANIC_CHILD";
    if std::env::var_os(CHILD).is_some() {
        #[derive(Debug)]
        struct PanicProcess;
        impl OwnedProcess for PanicProcess {
            fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
                panic!("recovery poll panic");
            }
            fn request_termination(&mut self) -> io::Result<()> {
                panic!("recovery termination panic");
            }
            fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
                panic!("recovery wait panic");
            }
        }
        let now = Instant::now();
        let mut workers = WorkerSupervisor::new(
            std::time::Duration::from_secs(1),
            std::time::Duration::from_secs(1),
            std::time::Duration::from_secs(1),
        )
        .unwrap();
        let worker = workers.adopt_trusted_child(PanicProcess, (), now).unwrap();
        drop(Coordinator::new(
            workers,
            worker,
            Session::new(1).unwrap(),
            IncomingChannels::start(io::empty(), io::empty()),
            OutgoingControl::start(io::sink()),
            (),
        ));
        std::thread::sleep(std::time::Duration::from_secs(10));
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["recovery_panic_aborts_subprocess", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + std::time::Duration::from_secs(15);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                assert_eq!(status.signal(), Some(6));
            }
            #[cfg(windows)]
            assert_eq!(status.code(), Some(0xC0000409u32 as i32));
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("recovery subprocess did not abort");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
