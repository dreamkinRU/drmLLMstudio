//! State-machine fixtures, not a sandbox or native containment test.
use drm_runtime::worker::*;
use std::io;
use std::process::ExitStatus;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

#[cfg(unix)]
fn successful_exit() -> ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    ExitStatus::from_raw(0)
}

#[cfg(windows)]
fn successful_exit() -> ExitStatus {
    use std::os::windows::process::ExitStatusExt;
    ExitStatus::from_raw(0)
}

#[derive(Debug)]
struct MockScope {
    exited: Arc<AtomicBool>,
    fail_kill: bool,
    fail_poll: bool,
}

impl OwnedProcess for MockScope {
    fn poll_exit(&mut self) -> io::Result<Option<ExitStatus>> {
        if self.fail_poll {
            return Err(io::Error::other("fixture poll failure"));
        }
        Ok(self.exited.load(Ordering::SeqCst).then(successful_exit))
    }

    fn request_termination(&mut self) -> io::Result<()> {
        if self.fail_kill {
            Err(io::Error::other("fixture termination failure"))
        } else {
            Ok(())
        }
    }

    fn wait_for_exit(&mut self) -> io::Result<ExitStatus> {
        self.poll_exit()?
            .ok_or_else(|| io::Error::other("fixture still active"))
    }
}

#[derive(Debug)]
struct ReservationProbe(Arc<AtomicBool>);

impl Drop for ReservationProbe {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn supervisor() -> WorkerSupervisor<ReservationProbe, MockScope> {
    WorkerSupervisor::new(
        Duration::from_secs(1),
        Duration::from_secs(1),
        Duration::from_millis(10),
    )
    .unwrap()
}

#[test]
fn termination_request_does_not_release_reservation() {
    let now = Instant::now();
    let exited = Arc::new(AtomicBool::new(false));
    let released = Arc::new(AtomicBool::new(false));
    let mut supervisor = supervisor();
    let id = supervisor
        .adopt_trusted_child(
            MockScope {
                exited: exited.clone(),
                fail_kill: false,
                fail_poll: false,
            },
            ReservationProbe(released.clone()),
            now,
        )
        .unwrap();
    supervisor.ready(id).unwrap();
    supervisor.request_stop(id, now).unwrap();
    assert_eq!(
        supervisor.poll(now + Duration::from_millis(20)),
        vec![WorkerEvent::KillRequested(id)]
    );
    assert!(!released.load(Ordering::SeqCst));
    assert_eq!(supervisor.state(id), Some(WorkerState::Terminating));
    exited.store(true, Ordering::SeqCst);
    assert_eq!(
        supervisor.poll(now + Duration::from_millis(30)),
        vec![WorkerEvent::Exited {
            id,
            success: true,
            code: Some(0),
        }]
    );
    assert!(released.load(Ordering::SeqCst));
}

#[test]
fn failed_termination_is_not_reported_as_exit() {
    let now = Instant::now();
    let exited = Arc::new(AtomicBool::new(false));
    let released = Arc::new(AtomicBool::new(false));
    let mut supervisor = supervisor();
    let id = supervisor
        .adopt_trusted_child(
            MockScope {
                exited: exited.clone(),
                fail_kill: true,
                fail_poll: false,
            },
            ReservationProbe(released.clone()),
            now,
        )
        .unwrap();
    supervisor.request_stop(id, now).unwrap();
    assert_eq!(
        supervisor.poll(now + Duration::from_millis(20)),
        vec![WorkerEvent::KillFailed(id)]
    );
    assert_eq!(supervisor.state(id), Some(WorkerState::EscalationFailed));
    assert!(!released.load(Ordering::SeqCst));
    exited.store(true, Ordering::SeqCst);
    supervisor.poll(now);
    assert!(released.load(Ordering::SeqCst));
}

#[test]
fn failed_poll_keeps_scope_and_reservation() {
    let now = Instant::now();
    let released = Arc::new(AtomicBool::new(false));
    let mut supervisor = supervisor();
    let id = supervisor
        .adopt_trusted_child(
            MockScope {
                exited: Arc::new(AtomicBool::new(false)),
                fail_kill: false,
                fail_poll: true,
            },
            ReservationProbe(released.clone()),
            now,
        )
        .unwrap();
    assert_eq!(supervisor.poll(now), vec![WorkerEvent::PollFailed(id)]);
    let overdue = now + Duration::from_secs(2);
    assert_eq!(
        supervisor.poll(overdue),
        vec![WorkerEvent::PollFailed(id), WorkerEvent::SendCancel(id)]
    );
    assert_eq!(
        supervisor.poll(overdue + Duration::from_millis(11)),
        vec![WorkerEvent::PollFailed(id), WorkerEvent::KillRequested(id)]
    );
    assert_eq!(supervisor.state(id), Some(WorkerState::Terminating));
    assert!(!supervisor.is_empty());
    assert!(!released.load(Ordering::SeqCst));
    // The failed-poll fixture has no real process. Production destruction with
    // unresolved owned scopes remains an open cleanup/containment requirement.
}
