//! Poll-driven supervisor of children obtained from a trusted launch adapter.
//! No PID attachment, arbitrary command launch, process tree containment or sandbox claims.
use std::collections::BTreeMap;
use std::io;
use std::process::{Child, ExitStatus};
use std::time::{Duration, Instant};

const MAX_WORKERS: usize = 32;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct WorkerId(u64);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerState {
    Starting,
    Ready,
    Busy,
    Stopping,
    Terminating,
    EscalationFailed,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerError {
    Capacity,
    Missing,
    InvalidTransition,
    InvalidTimeout,
    ReaperUnavailable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerEvent {
    SendCancel(WorkerId),
    KillRequested(WorkerId),
    KillFailed(WorkerId),
    PollFailed(WorkerId),
    Exited {
        id: WorkerId,
        success: bool,
        code: Option<i32>,
    },
}

/// Internal owned-process adapter. A backend must report exit only when the
/// entire scope it owns is finished; a root process exit alone is insufficient
/// for a process-tree backend. Implementations are part of the trusted host.
/// This interface is not evidence that a process is sandboxed.
pub trait OwnedProcess: Send + 'static {
    fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>>;
    fn request_termination(&mut self) -> io::Result<()>;
    fn wait_for_exit(&mut self) -> io::Result<ExitStatus>;
}

/// Direct-child scope only. Used for trusted engineering fixtures, never as
/// fallback for a policy requiring OS containment.
impl OwnedProcess for Child {
    fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
        self.try_wait()
    }

    fn request_termination(&mut self) -> io::Result<()> {
        self.kill()
    }

    fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
        self.wait()
    }
}

struct OwnedWorker<R, P> {
    child: P,
    // Retained until actual exit observed. R may be an RAII resource reservation.
    _reservation: R,
    state: WorkerState,
    deadline: Option<Instant>,
}

pub struct WorkerSupervisor<R: Send + 'static, P: OwnedProcess + Send + 'static = Child> {
    reaper: std::sync::mpsc::Sender<BTreeMap<WorkerId, OwnedWorker<R, P>>>,
    workers: BTreeMap<WorkerId, OwnedWorker<R, P>>,
    next: u64,
    startup_timeout: Duration,
    progress_timeout: Duration,
    grace: Duration,
}

impl<R: Send + 'static, P: OwnedProcess + Send + 'static> WorkerSupervisor<R, P> {
    pub fn new(
        startup_timeout: Duration,
        progress_timeout: Duration,
        grace: Duration,
    ) -> Result<Self, WorkerError> {
        if [startup_timeout, progress_timeout, grace]
            .iter()
            .any(|d| d.is_zero() || *d > Duration::from_secs(3600))
        {
            return Err(WorkerError::InvalidTimeout);
        }
        let (reaper, queue) = std::sync::mpsc::channel::<BTreeMap<WorkerId, OwnedWorker<R, P>>>();
        std::thread::Builder::new()
            .name("drm-worker-reaper".into())
            .spawn(move || {
                if let Ok(mut workers) = queue.recv() {
                    while !workers.is_empty() {
                        workers.retain(|_, worker| {
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                if matches!(worker.child.poll_exit(), Ok(Some(_))) {
                                    return false;
                                }
                                let _ = worker.child.request_termination();
                                true
                            }))
                            .unwrap_or(true)
                        });
                        if !workers.is_empty() {
                            std::thread::sleep(grace);
                        }
                    }
                }
            })
            .map_err(|_| WorkerError::ReaperUnavailable)?;
        Ok(Self {
            reaper,
            workers: BTreeMap::new(),
            next: 0,
            startup_timeout,
            progress_timeout,
            grace,
        })
    }

    /// Trusted internal launch boundary only. Caller's launch adapter must have already
    /// verified code trust and applicable OS containment; this type cannot establish them.
    /// On failure, return ownership of child/reservation, never silently abandon a child.
    pub fn adopt_trusted_child(
        &mut self,
        child: P,
        reservation: R,
        now: Instant,
    ) -> Result<WorkerId, (WorkerError, P, R)> {
        if self.workers.len() >= MAX_WORKERS {
            return Err((WorkerError::Capacity, child, reservation));
        }
        let Some(next) = self.next.checked_add(1) else {
            return Err((WorkerError::Capacity, child, reservation));
        };
        let Some(deadline) = now.checked_add(self.startup_timeout) else {
            return Err((WorkerError::InvalidTimeout, child, reservation));
        };
        self.next = next;
        let id = WorkerId(next);
        self.workers.insert(
            id,
            OwnedWorker {
                child,
                _reservation: reservation,
                state: WorkerState::Starting,
                deadline: Some(deadline),
            },
        );
        Ok(id)
    }

    /// Retry an unresolved scope on the next poll without relinquishing ownership.
    pub fn retry_quarantined(&mut self, id: WorkerId, now: Instant) -> Result<(), WorkerError> {
        let worker = self.workers.get_mut(&id).ok_or(WorkerError::Missing)?;
        if !matches!(
            worker.state,
            WorkerState::EscalationFailed | WorkerState::Terminating
        ) {
            return Err(WorkerError::InvalidTransition);
        }
        worker.deadline = Some(now);
        worker.state = WorkerState::Stopping;
        Ok(())
    }

    pub fn state(&self, id: WorkerId) -> Option<WorkerState> {
        self.workers.get(&id).map(|w| w.state)
    }
    pub fn len(&self) -> usize {
        self.workers.len()
    }
    pub fn is_empty(&self) -> bool {
        self.workers.is_empty()
    }

    pub fn ready(&mut self, id: WorkerId) -> Result<(), WorkerError> {
        let w = self.workers.get_mut(&id).ok_or(WorkerError::Missing)?;
        if w.state != WorkerState::Starting {
            return Err(WorkerError::InvalidTransition);
        }
        w.state = WorkerState::Ready;
        w.deadline = None;
        Ok(())
    }
    pub fn begin_work(&mut self, id: WorkerId, now: Instant) -> Result<(), WorkerError> {
        let w = self.workers.get_mut(&id).ok_or(WorkerError::Missing)?;
        if w.state != WorkerState::Ready {
            return Err(WorkerError::InvalidTransition);
        }
        w.deadline = Some(
            now.checked_add(self.progress_timeout)
                .ok_or(WorkerError::InvalidTimeout)?,
        );
        w.state = WorkerState::Busy;
        Ok(())
    }
    pub fn progress(&mut self, id: WorkerId, now: Instant) -> Result<(), WorkerError> {
        let w = self.workers.get_mut(&id).ok_or(WorkerError::Missing)?;
        if w.state != WorkerState::Busy {
            return Err(WorkerError::InvalidTransition);
        }
        w.deadline = Some(
            now.checked_add(self.progress_timeout)
                .ok_or(WorkerError::InvalidTimeout)?,
        );
        Ok(())
    }
    pub fn idle(&mut self, id: WorkerId) -> Result<(), WorkerError> {
        let w = self.workers.get_mut(&id).ok_or(WorkerError::Missing)?;
        if w.state != WorkerState::Busy {
            return Err(WorkerError::InvalidTransition);
        }
        w.state = WorkerState::Ready;
        w.deadline = None;
        Ok(())
    }

    /// Returns a control directive for LLM-01 to send on the owned IPC channel.
    /// Requesting stop does not claim that the process received it or exited.
    pub fn request_stop(
        &mut self,
        id: WorkerId,
        now: Instant,
    ) -> Result<Option<WorkerEvent>, WorkerError> {
        let w = self.workers.get_mut(&id).ok_or(WorkerError::Missing)?;
        if matches!(
            w.state,
            WorkerState::Stopping | WorkerState::Terminating | WorkerState::EscalationFailed
        ) {
            return Ok(None);
        }
        w.deadline = Some(
            now.checked_add(self.grace)
                .ok_or(WorkerError::InvalidTimeout)?,
        );
        w.state = WorkerState::Stopping;
        Ok(Some(WorkerEvent::SendCancel(id)))
    }

    /// Caller owns periodic polling off UI thread. Only owned scope handles are terminated.
    pub fn poll(&mut self, now: Instant) -> Vec<WorkerEvent> {
        let mut events = Vec::new();
        let mut exited = Vec::new();
        for (&id, w) in &mut self.workers {
            match w.child.poll_exit() {
                Ok(Some(status)) => {
                    events.push(WorkerEvent::Exited {
                        id,
                        success: status.success(),
                        code: status.code(),
                    });
                    exited.push(id);
                    continue;
                }
                Ok(None) => {}
                Err(_) => {
                    events.push(WorkerEvent::PollFailed(id));
                    // Continue enforcing an existing startup, progress, or stop deadline.
                    // An idle scope has no deadline, so begin cooperative shutdown.
                    if w.state == WorkerState::Ready {
                        w.state = WorkerState::Stopping;
                        w.deadline = Some(now.checked_add(self.grace).unwrap_or(now));
                        events.push(WorkerEvent::SendCancel(id));
                    }
                }
            }
            if w.deadline.is_none_or(|deadline| now < deadline) {
                continue;
            }
            match w.state {
                WorkerState::Starting | WorkerState::Busy => {
                    if let Some(deadline) = now.checked_add(self.grace) {
                        w.deadline = Some(deadline);
                        w.state = WorkerState::Stopping;
                        events.push(WorkerEvent::SendCancel(id));
                    } else {
                        w.deadline = None;
                        w.state = WorkerState::EscalationFailed;
                        events.push(WorkerEvent::KillFailed(id));
                    }
                }
                WorkerState::Stopping | WorkerState::EscalationFailed => {
                    w.deadline = now.checked_add(self.grace);
                    if w.child.request_termination().is_ok() {
                        w.state = WorkerState::Terminating;
                        events.push(WorkerEvent::KillRequested(id));
                    } else {
                        w.state = WorkerState::EscalationFailed;
                        events.push(WorkerEvent::KillFailed(id));
                    }
                }
                _ => {}
            }
        }
        for id in exited {
            self.workers.remove(&id);
        }
        events
    }
}
impl<R: Send + 'static, P: OwnedProcess + Send + 'static> Drop for WorkerSupervisor<R, P> {
    fn drop(&mut self) {
        let workers = std::mem::take(&mut self.workers);
        if let Err(error) = self.reaper.send(workers) {
            // Fail closed: never release reservations for unconfirmed scopes.
            std::mem::forget(error.0);
        }
    }
}

#[cfg(test)]
mod drop_tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    struct PollFailure(Arc<AtomicBool>);
    impl OwnedProcess for PollFailure {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            Err(io::Error::other("poll failed"))
        }
        fn request_termination(&mut self) -> io::Result<()> {
            self.0.store(true, Ordering::SeqCst);
            Ok(())
        }
        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            Err(io::Error::other("fixture"))
        }
    }

    struct Reservation(Arc<AtomicBool>);
    impl Drop for Reservation {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    struct ControlledExit {
        exited: Arc<AtomicBool>,
        attempted: Arc<AtomicBool>,
    }
    impl OwnedProcess for ControlledExit {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            if self.exited.load(Ordering::SeqCst) {
                #[cfg(unix)]
                use std::os::unix::process::ExitStatusExt;
                #[cfg(windows)]
                use std::os::windows::process::ExitStatusExt;
                Ok(Some(ExitStatus::from_raw(0)))
            } else {
                Ok(None)
            }
        }
        fn request_termination(&mut self) -> io::Result<()> {
            self.attempted.store(true, Ordering::SeqCst);
            panic!("injected backend panic");
        }
        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            panic!("blocking wait must not be used");
        }
    }

    #[test]
    fn reaper_retains_reservation_after_backend_panic_until_exit() {
        let released = Arc::new(AtomicBool::new(false));
        let exited = Arc::new(AtomicBool::new(false));
        let attempted = Arc::new(AtomicBool::new(false));
        let timeout = Duration::from_millis(10);
        let mut supervisor = WorkerSupervisor::new(timeout, timeout, timeout).unwrap();
        assert!(supervisor
            .adopt_trusted_child(
                ControlledExit {
                    exited: exited.clone(),
                    attempted: attempted.clone(),
                },
                Reservation(released.clone()),
                Instant::now(),
            )
            .is_ok());
        drop(supervisor);
        let deadline = Instant::now() + Duration::from_secs(2);
        while !attempted.load(Ordering::SeqCst) {
            assert!(Instant::now() < deadline);
            std::thread::sleep(timeout);
        }
        assert!(!released.load(Ordering::SeqCst));
        exited.store(true, Ordering::SeqCst);
        while !released.load(Ordering::SeqCst) {
            assert!(Instant::now() < deadline);
            std::thread::sleep(timeout);
        }
    }

    struct RetryTermination(Arc<std::sync::atomic::AtomicUsize>);
    impl OwnedProcess for RetryTermination {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            Ok(None)
        }
        fn request_termination(&mut self) -> io::Result<()> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Err(io::Error::other("termination failed"))
        }
        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            Err(io::Error::other("fixture"))
        }
    }

    #[test]
    fn explicit_retry_requires_quarantined_scope() {
        let now = Instant::now();
        let timeout = Duration::from_secs(1);
        let mut supervisor = WorkerSupervisor::new(timeout, timeout, timeout).unwrap();
        let id = supervisor
            .adopt_trusted_child(
                RetryTermination(Arc::new(std::sync::atomic::AtomicUsize::new(0))),
                (),
                now,
            )
            .ok()
            .unwrap();
        assert_eq!(
            supervisor.retry_quarantined(id, now),
            Err(WorkerError::InvalidTransition)
        );
        supervisor.request_stop(id, now).unwrap();
        assert_eq!(
            supervisor.poll(now + timeout),
            vec![WorkerEvent::KillFailed(id)]
        );
        supervisor.retry_quarantined(id, now + timeout).unwrap();
        assert_eq!(supervisor.state(id), Some(WorkerState::Stopping));
    }

    #[test]
    fn failed_termination_retries_without_releasing_reservation() {
        let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let timeout = Duration::from_secs(1);
        let now = Instant::now();
        let mut supervisor = WorkerSupervisor::new(timeout, timeout, timeout).unwrap();
        let id = supervisor
            .adopt_trusted_child(RetryTermination(attempts.clone()), (), now)
            .ok()
            .unwrap();
        supervisor.request_stop(id, now).unwrap();
        assert_eq!(
            supervisor.poll(now + timeout),
            vec![WorkerEvent::KillFailed(id)]
        );
        assert!(supervisor.poll(now + timeout).is_empty());
        assert_eq!(
            supervisor.poll(now + timeout * 2),
            vec![WorkerEvent::KillFailed(id)]
        );
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert_eq!(supervisor.len(), 1);
    }

    #[test]
    fn drop_attempts_termination_after_poll_failure() {
        let terminated = Arc::new(AtomicBool::new(false));
        let timeout = Duration::from_secs(1);
        let mut supervisor = WorkerSupervisor::new(timeout, timeout, timeout).unwrap();
        assert!(supervisor
            .adopt_trusted_child(PollFailure(terminated.clone()), (), Instant::now())
            .is_ok());
        drop(supervisor);
        let deadline = Instant::now() + Duration::from_secs(2);
        while !terminated.load(Ordering::SeqCst) {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod cancellation_drop_tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    struct Uncertain;
    impl OwnedProcess for Uncertain {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            Err(io::Error::other("poll failed"))
        }
        fn request_termination(&mut self) -> io::Result<()> {
            Err(io::Error::other("kill failed"))
        }
        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            Err(io::Error::other("wait failed"))
        }
    }

    struct ReservationProbe(Arc<AtomicBool>);
    impl Drop for ReservationProbe {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    struct Recovering {
        attempts: usize,
        exited: bool,
    }

    impl OwnedProcess for Recovering {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            if self.exited {
                #[cfg(unix)]
                use std::os::unix::process::ExitStatusExt;
                #[cfg(windows)]
                use std::os::windows::process::ExitStatusExt;
                Ok(Some(ExitStatus::from_raw(0)))
            } else {
                Ok(None)
            }
        }

        fn request_termination(&mut self) -> io::Result<()> {
            self.attempts += 1;
            if self.attempts == 1 {
                Err(io::Error::other("temporary failure"))
            } else {
                self.exited = true;
                Ok(())
            }
        }

        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            self.poll_exit()?.ok_or_else(|| io::Error::other("running"))
        }
    }

    #[test]
    fn retry_releases_only_after_observed_exit() {
        let released = Arc::new(AtomicBool::new(false));
        let now = Instant::now();
        let mut supervisor = WorkerSupervisor::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .unwrap();
        let id = supervisor
            .adopt_trusted_child(
                Recovering {
                    attempts: 0,
                    exited: false,
                },
                ReservationProbe(released.clone()),
                now,
            )
            .ok()
            .unwrap();
        supervisor.request_stop(id, now).unwrap();
        let later = now + Duration::from_secs(2);
        assert!(supervisor
            .poll(later)
            .contains(&WorkerEvent::KillFailed(id)));
        assert!(!released.load(Ordering::SeqCst));
        supervisor.retry_quarantined(id, later).unwrap();
        assert!(supervisor
            .poll(later)
            .contains(&WorkerEvent::KillRequested(id)));
        assert!(!released.load(Ordering::SeqCst));
        assert!(supervisor.poll(later).iter().any(|event| matches!(
            event, WorkerEvent::Exited { id: observed, .. } if *observed == id
        )));
        assert!(released.load(Ordering::SeqCst));
    }

    #[test]
    fn uncertain_exit_retains_reservation() {
        let released = Arc::new(AtomicBool::new(false));
        let mut supervisor = WorkerSupervisor::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(1),
        )
        .unwrap();
        assert!(supervisor
            .adopt_trusted_child(
                Uncertain,
                ReservationProbe(released.clone()),
                Instant::now()
            )
            .is_ok());
        drop(supervisor);
        assert!(!released.load(Ordering::SeqCst));
    }
}

#[cfg(test)]
mod health_tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    struct Running(Arc<AtomicBool>);

    impl OwnedProcess for Running {
        fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
            if self.0.load(Ordering::SeqCst) {
                #[cfg(unix)]
                use std::os::unix::process::ExitStatusExt;
                #[cfg(windows)]
                use std::os::windows::process::ExitStatusExt;
                Ok(Some(ExitStatus::from_raw(0)))
            } else {
                Ok(None)
            }
        }

        fn request_termination(&mut self) -> io::Result<()> {
            self.0.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
            self.poll_exit()?.ok_or_else(|| io::Error::other("running"))
        }
    }

    fn running() -> (Running, Arc<AtomicBool>) {
        let exited = Arc::new(AtomicBool::new(false));
        (Running(exited.clone()), exited)
    }

    #[test]
    fn regular_progress_distinguishes_long_work_from_a_hang() {
        let now = Instant::now();
        let progress_timeout = Duration::from_secs(5);
        let grace = Duration::from_secs(1);
        let mut supervisor =
            WorkerSupervisor::new(Duration::from_secs(30), progress_timeout, grace).unwrap();
        let (process, _) = running();
        let id = supervisor
            .adopt_trusted_child(process, (), now)
            .ok()
            .unwrap();
        supervisor.ready(id).unwrap();
        supervisor.begin_work(id, now).unwrap();

        for seconds in [4, 8, 12] {
            let at = now + Duration::from_secs(seconds);
            assert!(supervisor.poll(at).is_empty());
            supervisor.progress(id, at).unwrap();
            assert_eq!(supervisor.state(id), Some(WorkerState::Busy));
        }

        let last_progress = now + Duration::from_secs(12);
        assert_eq!(
            supervisor.poll(last_progress + progress_timeout),
            vec![WorkerEvent::SendCancel(id)]
        );
        assert_eq!(supervisor.state(id), Some(WorkerState::Stopping));
        assert_eq!(
            supervisor.poll(last_progress + progress_timeout + grace),
            vec![WorkerEvent::KillRequested(id)]
        );
        assert!(supervisor
            .poll(last_progress + progress_timeout + grace)
            .iter()
            .any(
                |event| matches!(event, WorkerEvent::Exited { id: observed, .. } if *observed == id)
            ));
        assert!(supervisor.is_empty());
    }

    #[test]
    fn missing_progress_escalates_busy_but_not_idle_at_the_same_poll() {
        let now = Instant::now();
        let timeout = Duration::from_secs(5);
        let mut supervisor =
            WorkerSupervisor::new(timeout, timeout, Duration::from_secs(1)).unwrap();
        let (idle_process, _) = running();
        let (busy_process, _) = running();
        let idle = supervisor
            .adopt_trusted_child(idle_process, (), now)
            .ok()
            .unwrap();
        let busy = supervisor
            .adopt_trusted_child(busy_process, (), now)
            .ok()
            .unwrap();
        supervisor.ready(idle).unwrap();
        supervisor.ready(busy).unwrap();
        supervisor.begin_work(busy, now).unwrap();

        assert!(supervisor
            .poll(now + timeout - Duration::from_millis(1))
            .is_empty());
        assert_eq!(
            supervisor.poll(now + timeout),
            vec![WorkerEvent::SendCancel(busy)]
        );
        assert_eq!(supervisor.state(idle), Some(WorkerState::Ready));
        assert_eq!(supervisor.state(busy), Some(WorkerState::Stopping));
    }

    #[test]
    fn progress_before_busy_does_not_extend_the_startup_deadline() {
        let now = Instant::now();
        let timeout = Duration::from_secs(5);
        let mut supervisor =
            WorkerSupervisor::new(timeout, timeout, Duration::from_secs(1)).unwrap();
        let (process, _) = running();
        let id = supervisor
            .adopt_trusted_child(process, (), now)
            .ok()
            .unwrap();

        assert_eq!(
            supervisor.progress(id, now),
            Err(WorkerError::InvalidTransition)
        );
        assert!(supervisor
            .poll(now + timeout - Duration::from_millis(1))
            .is_empty());
        assert_eq!(
            supervisor.poll(now + timeout),
            vec![WorkerEvent::SendCancel(id)]
        );
        assert_eq!(supervisor.state(id), Some(WorkerState::Stopping));
    }
}
