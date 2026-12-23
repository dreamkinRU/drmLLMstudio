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
        drm_llm::protocol::read_frame(&mut outgoing, drm_llm::protocol::Channel::Control).unwrap(),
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
        drm_llm::protocol::read_frame(&mut outgoing, drm_llm::protocol::Channel::Control).unwrap(),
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
        drm_llm::protocol::read_frame(&mut outgoing, drm_llm::protocol::Channel::Control).unwrap(),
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
        drm_llm::protocol::read_frame(&mut outgoing, drm_llm::protocol::Channel::Control).unwrap(),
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

#[test]
fn batch_generation_read_validates_input_before_platform_principal() {
    let mut c = core();
    c.start().unwrap();
    c.activate_storage(PathBuf::from(":memory:")).unwrap();
    // Empty batch is rejected as invalid input on every platform, before the
    // OS principal is resolved.
    assert_eq!(
        c.submit_process_generations_batch(vec![]),
        Err(CoreError::Configuration)
    );
    // Control-character id is rejected identically.
    assert_eq!(
        c.submit_process_generations_batch(vec!["bad\nid".into()]),
        Err(CoreError::Configuration)
    );
    // Over-long id is rejected identically.
    assert_eq!(
        c.submit_process_generations_batch(vec!["x".repeat(129)]),
        Err(CoreError::Configuration)
    );
    c.shutdown().unwrap();
}

#[cfg(windows)]
#[test]
fn batch_generation_read_returns_owned_records_in_order() {
    let mut c = core();
    c.start().unwrap();
    c.activate_storage(PathBuf::from(":memory:")).unwrap();
    let caller = Core::process_principal().unwrap();
    c.configure_grant(
        &caller,
        Action::CreateSession,
        Scope::Resource("batch-session".into()),
        Some(Grant::Allow),
    )
    .unwrap();
    let create = request(Command::CreateSession(CreateSessionParams {
        session_id: "batch-session".into(),
    }));
    assert!(matches!(
        c.submit(&caller, create),
        Ok(CoreReply::Completed(CoreResult::SessionCreated { .. }))
    ));
    for (id, prompt) in [("bg1", "first"), ("bg2", "second")] {
        let chat = c
            .start_process_local_chat(
                id.into(),
                "batch-session".into(),
                format!("epoch-{id}"),
                prompt.into(),
            )
            .unwrap();
        let mut chat = chat;
        chat.append("reply-text").unwrap();
        chat.finish(drm_contracts::GenerationState::Completed)
            .unwrap();
    }
    let records = c
        .submit_process_generations_batch(vec!["bg2".into(), "bg1".into()])
        .unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].id, "bg2");
    assert_eq!(records[0].prompt, "second");
    assert_eq!(records[1].id, "bg1");
    assert_eq!(records[1].prompt, "first");
    // Unknown id rejects the entire batch (fail-closed).
    assert!(c
        .submit_process_generations_batch(vec!["bg1".into(), "missing".into()])
        .is_err());
    c.shutdown().unwrap();
}
