use drm_composition::durable_chat::{ChatError, DurableChat};
use drm_contracts::{dto::Delta, GenerationState, Sequence};
use drm_storage::{StorageWorker, Terminal, Write};
use std::path::PathBuf;

fn database() -> StorageWorker {
    let db = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    db.submit(Write::CreateSessionOnce {
            caller_id: "fixture-owner".into(),
            operation_id: "fixture-session".into(),
            id: "s".into(),
        })
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    db
}

fn start(db: &StorageWorker) -> DurableChat<'_> {
    DurableChat::start(
        db,
        "g".into(),
        "s".into(),
        "epoch".into(),
        "prompt".into(),
        "profile".into(),
    )
    .unwrap()
}

fn seq(n: u64) -> Sequence {
    n.to_string().parse().unwrap()
}

fn delta(n: u64, text: &str) -> Delta {
    Delta {
        generation_id: "g".into(),
        stream_epoch: "epoch".into(),
        seq: seq(n),
        append_utf8: text.into(),
    }
}

#[test]
fn terminal_before_text_waits_for_durable_watermark() {
    let db = database();
    let mut chat = start(&db);
    chat.accept_delta(delta(1, "Привет")).unwrap();
    chat.accept_terminal("g", "epoch", seq(2), GenerationState::Completed)
        .unwrap();
    assert_eq!(chat.snapshot().unwrap().status, GenerationState::Streaming);
    chat.accept_delta(delta(2, " мир")).unwrap();
    let snap = chat.snapshot().unwrap();
    assert_eq!(snap.status, GenerationState::Completed);
    assert_eq!(snap.persisted_through_seq, seq(2));
    assert_eq!(snap.text, "Привет мир");
    let stored = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(stored.text, snap.text);
    assert_eq!(stored.state, snap.status);
    assert_eq!(stored.persisted_seq, snap.through_seq);
    assert_eq!(chat.accept_delta(delta(3, "!")), Err(ChatError::Terminal));
}

#[test]
fn wrong_epoch_gap_and_duplicate_do_not_write() {
    let db = database();
    let mut chat = start(&db);
    let mut wrong = delta(1, "wrong");
    wrong.stream_epoch = "another".into();
    assert_eq!(chat.accept_delta(wrong), Err(ChatError::Identity));
    assert_eq!(chat.accept_delta(delta(2, "gap")), Err(ChatError::Sequence));
    chat.accept_delta(delta(1, "ok")).unwrap();
    assert_eq!(
        chat.accept_delta(delta(1, "duplicate")),
        Err(ChatError::Sequence)
    );
    assert_eq!(
        chat.accept_terminal("g", "epoch", seq(0), GenerationState::Completed),
        Err(ChatError::Terminal)
    );
    assert_eq!(chat.snapshot().unwrap().text, "ok");
    let stored = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(stored.text, "ok");
    assert_eq!(stored.persisted_seq, seq(1));
}

#[test]
fn cancellation_can_race_with_actual_completion() {
    let db = database();
    let mut chat = start(&db);
    assert!(chat.request_cancel().unwrap());
    assert!(!chat.request_cancel().unwrap());
    chat.accept_delta(delta(1, "last")).unwrap();
    assert_eq!(chat.snapshot().unwrap().status, GenerationState::Stopping);
    chat.accept_terminal("g", "epoch", seq(1), GenerationState::Completed)
        .unwrap();
    assert_eq!(chat.snapshot().unwrap().status, GenerationState::Completed);
}

#[test]
fn cancellation_waits_for_worker_terminal_before_durable_cancelled() {
    let db = database();
    let mut chat = start(&db);
    chat.accept_delta(delta(1, "committed prefix")).unwrap();
    assert!(chat.request_cancel().unwrap());
    assert!(!chat.request_cancel().unwrap());
    assert_eq!(chat.snapshot().unwrap().status, GenerationState::Stopping);
    let before = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(before.state, GenerationState::Streaming);
    assert_eq!(before.persisted_seq, seq(1));

    // This terminal must originate from the authenticated owned worker.
    chat.accept_terminal("g", "epoch", seq(1), GenerationState::Cancelled)
        .unwrap();
    let after = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(after.state, GenerationState::Cancelled);
    assert_eq!(after.persisted_seq, seq(1));
    assert_eq!(after.text, "committed prefix");
    assert_eq!(
        chat.accept_delta(delta(2, "late")),
        Err(ChatError::Terminal)
    );
}

#[test]
fn cancellation_never_trusts_foreign_epoch_terminal() {
    let db = database();
    let mut chat = start(&db);
    assert!(chat.request_cancel().unwrap());
    assert_eq!(
        chat.accept_terminal("g", "foreign", seq(0), GenerationState::Cancelled),
        Err(ChatError::Identity)
    );
    let record = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(record.state, GenerationState::Created);
    assert_eq!(record.persisted_seq, seq(0));
    // An authenticated terminal is still needed for a cancellation.
    chat.accept_terminal("g", "epoch", seq(0), GenerationState::Cancelled)
        .unwrap();
    let record = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(record.state, GenerationState::Cancelled);
}

#[test]
fn interruption_keeps_durable_prefix_not_invented_completion() {
    let db = database();
    let mut chat = start(&db);
    chat.accept_delta(delta(1, "prefix")).unwrap();
    chat.accept_terminal("g", "epoch", seq(2), GenerationState::Completed)
        .unwrap();
    chat.interrupt_after_scope_exit().unwrap();
    let snap = chat.snapshot().unwrap();
    assert_eq!(snap.status, GenerationState::Interrupted);
    assert_eq!(snap.text, "prefix");
    assert_eq!(snap.through_seq, seq(1));
    let stored = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(stored.state, GenerationState::Interrupted);
    assert_eq!(stored.text, "prefix");
}

#[test]
fn conflicting_database_write_seals_coordinator() {
    let db = database();
    let mut chat = start(&db);
    db.submit(Write::Finish {
        generation_id: "g".into(),
        status: Terminal::Failed,
    })
    .unwrap()
    .recv()
    .unwrap()
    .unwrap();
    assert!(matches!(
        chat.accept_delta(delta(1, "not committed")),
        Err(ChatError::Storage(_))
    ));
    assert_eq!(chat.snapshot(), Err(ChatError::Unresolved));
    assert_eq!(chat.request_cancel(), Err(ChatError::Unresolved));
}

#[test]
fn reconnect_uses_snapshot_then_ignores_late_epoch_and_duplicate() {
    let db = database();
    let mut chat = start(&db);
    let mut subscriber = chat.subscribe().unwrap();
    let first = delta(1, "один");
    chat.accept_delta(first.clone()).unwrap();
    subscriber.observe(&first).unwrap();
    drop(subscriber);
    chat.accept_delta(delta(2, " два")).unwrap();
    let mut resumed = chat.subscribe().unwrap();
    let before = resumed.view().clone();
    let mut late = delta(3, "устарело");
    late.stream_epoch = "previous".into();
    resumed.observe(&late).unwrap();
    resumed.observe(&first).unwrap();
    assert_eq!(resumed.view(), &before);
    let next = delta(3, " три");
    chat.accept_delta(next.clone()).unwrap();
    resumed.observe(&next).unwrap();
    assert_eq!(resumed.view(), &chat.snapshot().unwrap());
}

fn with_full_queue(db: &StorageWorker, path: &std::path::Path, check: impl FnOnce()) {
    use drm_storage::StorageError;
    let locker = rusqlite::Connection::open(path).unwrap();
    locker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut queued = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    // One writer waiting for the lock and 32 entries in the bounded queue.
    while queued.len() < 33 {
        assert!(std::time::Instant::now() < deadline);
        match db.submit(Write::CreateSession {
            id: format!("queued-{}", queued.len()),
        }) {
            Ok(reply) => queued.push(reply),
            Err(StorageError::Busy) => std::thread::yield_now(),
            Err(error) => panic!("unexpected admission error: {error:?}"),
        }
    }
    check();
    locker.execute_batch("ROLLBACK").unwrap();
    for reply in queued {
        reply.recv().unwrap().unwrap();
    }
}

#[test]
fn full_queue_allows_retry_of_the_same_uncommitted_delta() {
    use drm_storage::StorageError;
    let path = std::env::temp_dir().join(format!(
        "drm-chat-busy-{}-{:?}.db",
        std::process::id(),
        std::thread::current().id()
    ));
    let db = StorageWorker::start(path.clone()).unwrap();
    db.submit(Write::CreateSessionOnce {
            caller_id: "fixture-owner".into(),
            operation_id: "fixture-session".into(),
            id: "s".into(),
        })
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    let mut chat = start(&db);
    with_full_queue(&db, &path, || {
        assert_eq!(
            chat.accept_delta(delta(1, "текст")),
            Err(ChatError::Storage(StorageError::Busy))
        );
        assert_eq!(chat.snapshot().unwrap().through_seq, seq(0));
    });
    chat.accept_delta(delta(1, "текст")).unwrap();
    chat.accept_terminal("g", "epoch", seq(1), GenerationState::Completed)
        .unwrap();
    let saved = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(saved.text, "текст");
    assert_eq!(saved.persisted_seq, seq(1));
    drop(chat);
    db.shutdown().unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn drained_terminal_survives_queue_pressure_worker_exit_and_database_reopen() {
    for terminal in [
        GenerationState::Completed,
        GenerationState::Cancelled,
        GenerationState::Failed,
    ] {
        let path = std::env::temp_dir().join(format!(
            "drm-terminal-{}-{:?}-{}.db",
            std::process::id(),
            std::thread::current().id(),
            terminal.as_str()
        ));
        let db = StorageWorker::start(path.clone()).unwrap();
        db.submit(Write::CreateSessionOnce {
            caller_id: "fixture-owner".into(),
            operation_id: "fixture-session".into(),
            id: "s".into(),
        })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        let mut chat = start(&db);
        if terminal == GenerationState::Cancelled {
            assert!(chat.request_cancel().unwrap());
        }
        chat.accept_delta(delta(1, "сохранённый текст")).unwrap();
        with_full_queue(&db, &path, || {
            assert_eq!(
                chat.accept_terminal("g", "epoch", seq(1), terminal),
                Err(ChatError::TerminalWritePending)
            );
            assert_eq!(
                chat.interrupt_after_scope_exit(),
                Err(ChatError::TerminalWritePending)
            );
        });
        chat.interrupt_after_scope_exit().unwrap();
        let snapshot = chat.snapshot().unwrap();
        drop(chat);
        db.shutdown().unwrap();

        let reopened = StorageWorker::start(path.clone()).unwrap();
        let saved = reopened
            .query_generation_owned("fixture-owner".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        let history = reopened
            .query_history_owned("fixture-owner".into(), "s".into(), 1)
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        reopened.shutdown().unwrap();
        std::fs::remove_file(path).unwrap();

        assert_eq!(saved.state, terminal);
        assert_eq!(snapshot.status, saved.state);
        assert_eq!(saved.text, "сохранённый текст");
        assert_eq!(saved.persisted_seq, seq(1));
        assert_eq!(history[0].generation_id, saved.id);
        assert_eq!(history[0].state, saved.state);
        assert_eq!(history[0].persisted_seq, saved.persisted_seq);
    }
}

#[test]
fn process_exit_after_checkpoint_keeps_only_the_confirmed_prefix() {
    const CHILD_DB: &str = "DRM_TEST_CHECKPOINT_EXIT_DB";
    if let Some(path) = std::env::var_os(CHILD_DB) {
        let db = StorageWorker::start(path.into()).unwrap();
        db.submit(Write::CreateSessionOnce {
            caller_id: "fixture-owner".into(),
            operation_id: "fixture-session".into(),
            id: "s".into(),
        })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        let mut chat = start(&db);
        chat.accept_delta(delta(1, "первая часть")).unwrap();
        chat.accept_terminal("g", "epoch", seq(2), GenerationState::Completed)
            .unwrap();
        // Leave without running destructors, before the announced final delta arrives.
        std::process::exit(42);
    }

    let dir = std::env::temp_dir().join(format!(
        "drm-test-checkpoint-exit-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("chat.sqlite3");
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "process_exit_after_checkpoint_keeps_only_the_confirmed_prefix",
        ])
        .env(CHILD_DB, &path)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(42));
    let db = StorageWorker::start(path).unwrap();
    let saved = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    db.shutdown().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(saved.text, "первая часть");
    assert_eq!(saved.persisted_seq, seq(1));
    assert_eq!(saved.state, GenerationState::Streaming);
}

#[test]
fn owned_coordinator_keeps_storage_alive_until_terminal() {
    use std::sync::Arc;
    let db = Arc::new(database());
    let mut chat = DurableChat::start_owned(
        Arc::clone(&db),
        "g".into(),
        "s".into(),
        "epoch".into(),
        "prompt".into(),
        "profile".into(),
    )
    .unwrap();
    assert_eq!(Arc::strong_count(&db), 2);
    chat.accept_delta(delta(1, "owned")).unwrap();
    chat.accept_terminal("g", "epoch", seq(1), GenerationState::Completed)
        .unwrap();
    drop(chat);
    let db = Arc::try_unwrap(db)
        .ok()
        .expect("coordinator released storage");
    let stored = db
        .query_generation_owned("fixture-owner".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(stored.text, "owned");
    assert_eq!(stored.state, GenerationState::Completed);
    db.shutdown().unwrap();
}
