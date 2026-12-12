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

pub struct WorkerSupervisor<R: Send + 'static, P: OwnedProcess = Child> {
    workers: BTreeMap<WorkerId, OwnedWorker<R, P>>,
    next: u64,
    startup_timeout: Duration,
    progress_timeout: Duration,
    grace: Duration,
}

impl<R: Send + 'static, P: OwnedProcess> WorkerSupervisor<R, P> {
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
        Ok(Self {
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

    /// Retry termination of a quarantined scope without releasing its reservation.
    pub fn retry_quarantined(&mut self, id: WorkerId, now: Instant) -> Result<(), WorkerError> {
        let w = self.workers.get_mut(&id).ok_or(WorkerError::Missing)?;
        if !matches!(
            w.state,
            WorkerState::EscalationFailed | WorkerState::Terminating
        ) {
            return Err(WorkerError::InvalidTransition);
        }
        w.deadline = Some(now);
        w.state = WorkerState::Stopping;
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
                WorkerState::Stopping => {
                    w.deadline = None;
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
impl<R: Send + 'static, P: OwnedProcess> Drop for WorkerSupervisor<R, P> {
    fn drop(&mut self) {
        // Fail closed: quarantine ownership for the remaining host lifetime
        // if exit cannot be established. Explicit shutdown is preferred.
        for (_, mut worker) in std::mem::take(&mut self.workers) {
            let exited = matches!(worker.child.poll_exit(), Ok(Some(_)))
                || (worker.child.request_termination().is_ok()
                    && worker.child.wait_for_exit().is_ok());
            if !exited {
                // Transfer ownership to a recovery thread. Failure to create
                // the thread must not unwind and release an unproven scope.
                let owned = std::sync::Arc::new(std::sync::Mutex::new(Some(worker)));
                let recovery = owned.clone();
                if std::thread::Builder::new()
                    .name("drm-scope-recovery".into())
                    .spawn(move || {
                        let mut worker = recovery.lock().unwrap().take().unwrap();
                        loop {
                            if matches!(worker.child.poll_exit(), Ok(Some(_))) {
                                break;
                            }
                            let _ = worker.child.request_termination();
                            std::thread::sleep(Duration::from_secs(5));
                        }
                    })
                    .is_err()
                {
                    std::process::abort();
                }
            }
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
