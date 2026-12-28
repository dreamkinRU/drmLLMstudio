use drm_storage::{Receipt, StorageWorker, Terminal, Write};
use rusqlite::{Connection, MAIN_DB};
use std::path::Path;

fn submit(worker: &StorageWorker, command: Write) -> Receipt {
    worker
        .submit(command)
        .unwrap()
        .recv()
        .unwrap()
        .unwrap()
}

fn quick_check(path: &Path) -> String {
    let db = Connection::open(path).unwrap();
    db.query_row("PRAGMA quick_check", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn backup_restore_roundtrip_preserves_owned_history_in_separate_location() {
    let root = std::env::temp_dir().join(format!(
        "drm-backup-restore-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    let source_path = root.join("source.sqlite3");
    let backup_path = root.join("backup.sqlite3");
    let restore_path = root.join("restored.sqlite3");

    let worker = StorageWorker::start(source_path.clone()).unwrap();
    let create = || Write::CreateSessionOnce {
        caller_id: "alice".into(),
        operation_id: "create-session".into(),
        id: "session".into(),
    };
    assert_eq!(submit(&worker, create()), Receipt::Committed);
    submit(
        &worker,
        Write::StartGenerationForOwner {
            caller_id: "alice".into(),
            id: "generation".into(),
            session_id: "session".into(),
            prompt: "persistent prompt".into(),
            snapshot: "{}".into(),
        },
    );
    submit(
        &worker,
        Write::Checkpoint {
            generation_id: "generation".into(),
            seq: "1".parse().unwrap(),
            text: "persistent ".into(),
        },
    );
    submit(
        &worker,
        Write::Checkpoint {
            generation_id: "generation".into(),
            seq: "2".parse().unwrap(),
            text: "history".into(),
        },
    );
    submit(
        &worker,
        Write::Finish {
            generation_id: "generation".into(),
            status: Terminal::Completed,
        },
    );
    let expected_record = worker
        .query_generation_owned("alice".into(), "generation".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    let expected_history = worker
        .query_history_owned("alice".into(), "session".into(), 100)
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(expected_record.text, "persistent history");
    assert_eq!(expected_history.len(), 1);
    worker.shutdown().unwrap();

    let source = Connection::open(&source_path).unwrap();
    source.backup(MAIN_DB, &backup_path, None).unwrap();
    drop(source);
    assert_eq!(quick_check(&backup_path), "ok");
    let source_bytes = std::fs::read(&source_path).unwrap();

    let mut restored = Connection::open(&restore_path).unwrap();
    restored
        .restore(
            MAIN_DB,
            &backup_path,
            None::<fn(rusqlite::backup::Progress)>,
        )
        .unwrap();
    drop(restored);
    assert_eq!(quick_check(&restore_path), "ok");
    assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);

    let restored_worker = StorageWorker::start(restore_path).unwrap();
    assert_eq!(
        submit(&restored_worker, create()),
        Receipt::ExistingOperation {
            state: "succeeded".into()
        }
    );
    let restored_record = restored_worker
        .query_generation_owned("alice".into(), "generation".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    let restored_history = restored_worker
        .query_history_owned("alice".into(), "session".into(), 100)
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(restored_record, expected_record);
    assert_eq!(restored_history, expected_history);
    restored_worker.shutdown().unwrap();

    let source_worker = StorageWorker::start(source_path).unwrap();
    let source_record = source_worker
        .query_generation_owned("alice".into(), "generation".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(source_record.text, "persistent history");
    source_worker.shutdown().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
