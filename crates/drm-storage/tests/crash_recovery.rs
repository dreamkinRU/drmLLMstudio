use drm_storage::{Receipt, StorageWorker, Terminal, Write};
use rusqlite::Connection;

fn submit(worker: &StorageWorker, command: Write) -> Receipt {
    worker.submit(command).unwrap().recv().unwrap().unwrap()
}

fn quick_check(path: &std::path::Path) -> String {
    let db = Connection::open(path).unwrap();
    db.query_row("PRAGMA quick_check", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn abandoned_connection_recovers_committed_history_on_reopen() {
    let root = std::env::temp_dir().join(format!("drm-crash-recovery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    let db_path = root.join("crash.sqlite3");

    let worker = StorageWorker::start(db_path.clone()).unwrap();
    submit(
        &worker,
        Write::CreateSessionOnce {
            caller_id: "alice".into(),
            operation_id: "create-session".into(),
            id: "session".into(),
        },
    );
    submit(
        &worker,
        Write::StartGenerationForOwner {
            caller_id: "alice".into(),
            id: "generation".into(),
            session_id: "session".into(),
            prompt: "crash prompt".into(),
            snapshot: "{}".into(),
        },
    );
    for (seq, text) in [("1", "persistent "), ("2", "crash "), ("3", "history")] {
        submit(
            &worker,
            Write::Checkpoint {
                generation_id: "generation".into(),
                seq: seq.parse().unwrap(),
                text: text.into(),
            },
        );
    }
    submit(
        &worker,
        Write::Finish {
            generation_id: "generation".into(),
            status: Terminal::Completed,
        },
    );
    // Simulate a crash: leak the worker so no clean shutdown/checkpoint runs.
    std::mem::forget(worker);

    assert_eq!(quick_check(&db_path), "ok");
    let reopened = StorageWorker::start(db_path.clone()).unwrap();
    let record = reopened
        .query_generation_owned("alice".into(), "generation".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(record.text, "persistent crash history");
    let history = reopened
        .query_history_owned("alice".into(), "session".into(), 100)
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].generation_id, "generation");
    assert_eq!(history[0].persisted_seq, 3u64.into());
    reopened.shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}
