//! Poll-driven supervisor of children obtained from a trusted launch adapter.
//! No PID attachment, arbitrary command launch, process tree containment or sandbox claims.
use std::collections::BTreeMap;
use std::process::Child;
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

struct OwnedWorker<R> {
    child: Child,
    // Retained until actual exit observed. R may be an RAII resource reservation.
    _reservation: R,
    state: WorkerState,
    deadline: Option<Instant>,
}

pub struct WorkerSupervisor<R> {
    workers: BTreeMap<WorkerId, OwnedWorker<R>>,
    next: u64,
    startup_timeout: Duration,
    progress_timeout: Duration,
    grace: Duration,
}

impl<R> WorkerSupervisor<R> {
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
        child: Child,
        reservation: R,
        now: Instant,
    ) -> Result<WorkerId, (WorkerError, Child, R)> {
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

    /// Caller owns periodic polling off UI thread. Only direct owned child handles are killed.
    pub fn poll(&mut self, now: Instant) -> Vec<WorkerEvent> {
        let mut events = Vec::new();
        let mut exited = Vec::new();
        for (&id, w) in &mut self.workers {
            match w.child.try_wait() {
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
                    continue;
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
                    if w.child.kill().is_ok() {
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
impl<R> Drop for WorkerSupervisor<R> {
    fn drop(&mut self) {
        // Explicit shutdown must reap workers before normal destruction. Last resort
        // only: direct child kill and wait, not bounded or proof of descendant cleanup.
        for worker in self.workers.values_mut() {
            if matches!(worker.child.try_wait(), Ok(None)) && worker.child.kill().is_ok() {
                let _ = worker.child.wait();
            }
        }
    }
}
