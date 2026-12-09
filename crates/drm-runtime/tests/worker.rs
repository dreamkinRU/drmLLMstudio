use drm_runtime::worker::*;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
#[ignore = "child-only fixture; launched explicitly by supervisor integration tests"]
fn worker_fixture() {
    std::thread::sleep(Duration::from_secs(30));
}

fn fixture() -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "worker_fixture"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn owns_direct_child_and_reaps_after_escalation() {
    let now = Instant::now();
    let mut s = WorkerSupervisor::new(
        Duration::from_secs(1),
        Duration::from_secs(1),
        Duration::from_millis(50),
    )
    .unwrap();
    let id = s.adopt_trusted_child(fixture(), (), now).unwrap();
    s.ready(id).unwrap();
    s.begin_work(id, now).unwrap();
    assert_eq!(
        s.request_stop(id, now),
        Ok(Some(WorkerEvent::SendCancel(id)))
    );
    assert_eq!(s.request_stop(id, now), Ok(None));
    let events = s.poll(now + Duration::from_millis(100));
    assert!(events.contains(&WorkerEvent::KillRequested(id)) || s.is_empty());
    let deadline = Instant::now() + Duration::from_secs(5);
    while !s.is_empty() && Instant::now() < deadline {
        s.poll(Instant::now());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(s.is_empty());
}

#[test]
fn idle_worker_is_not_marked_hung_by_work_timeout() {
    let now = Instant::now();
    let mut s = WorkerSupervisor::new(
        Duration::from_secs(1),
        Duration::from_secs(1),
        Duration::from_millis(50),
    )
    .unwrap();
    let id = s.adopt_trusted_child(fixture(), (), now).unwrap();
    s.ready(id).unwrap();
    assert!(s.poll(now + Duration::from_secs(10)).is_empty());
    assert_eq!(s.state(id), Some(WorkerState::Ready));
    // Drop is best-effort fallback; primary shutdown path tested above.
}
