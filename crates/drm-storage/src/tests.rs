use crate::db::{
    apply, open, read_generation, read_generations_batch, read_history, APPLICATION_ID, SCHEMA,
};
use crate::types::{Receipt, StorageError, Terminal, Write, MAX_HISTORY};
use crate::StorageWorker;
use drm_contracts::{GenerationState, Sequence};
use rusqlite::{params, Connection};
use std::path::PathBuf;

fn db() -> Connection {
    open(PathBuf::from(":memory:")).unwrap()
}
fn start(db: &mut Connection) {
    apply(
        db,
        Write::CreateSessionOnce {
            caller_id: "alice".into(),
            operation_id: "start-session".into(),
            id: "s".into(),
        },
    )
    .unwrap();
    apply(
        db,
        Write::StartGenerationForOwner {
            caller_id: "alice".into(),
            id: "g".into(),
            session_id: "s".into(),
            prompt: "hello".into(),
            snapshot: "{} test".into(),
        },
    )
    .unwrap();
}
#[test]
fn generation_write_requires_owner() {
    let mut db = db();
    start(&mut db);
    for caller in ["bob", "alice"] {
        let result = apply(
            &mut db,
            Write::StartGenerationForOwner {
                caller_id: caller.into(),
                id: "new-generation".into(),
                session_id: "s".into(),
                prompt: "p".into(),
                snapshot: "{}".into(),
            },
        );
        if caller == "bob" {
            assert!(matches!(result, Err(StorageError::AccessDenied)));
        } else {
            assert!(result.is_ok());
        }
    }
}

#[test]
fn ownership_is_atomic_and_legacy_is_not_claimed() {
    let mut db = db();
    apply(
        &mut db,
        Write::CreateSession {
            id: "legacy".into(),
        },
    )
    .unwrap();
    let create = |caller: &str, id: &str| Write::CreateSessionOnce {
        caller_id: caller.into(),
        operation_id: "op".into(),
        id: id.into(),
    };
    assert_eq!(
        apply(&mut db, create("alice", "owned")),
        Ok(Receipt::Committed)
    );
    assert!(apply(&mut db, create("bob", "owned")).is_err());
    assert!(apply(&mut db, create("bob", "legacy")).is_err());
    let owner = |id: &str| -> Option<String> {
        db.query_row("SELECT owner_id FROM sessions WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .unwrap()
    };
    assert_eq!(owner("owned").as_deref(), Some("alice"));
    assert_eq!(owner("legacy"), None);
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM operations WHERE caller_id='bob'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}
#[test]
fn owned_reads_deny_foreign_legacy_missing_and_cross_session_cursor() {
    let mut db = db();
    let create = |id: &str, owner: &str| Write::CreateSessionOnce {
        caller_id: owner.into(),
        operation_id: format!("create-{id}"),
        id: id.into(),
    };
    apply(&mut db, create("alice-s", "alice")).unwrap();
    apply(&mut db, create("bob-s", "bob")).unwrap();
    apply(
        &mut db,
        Write::CreateSession {
            id: "legacy".into(),
        },
    )
    .unwrap();
    for (generation, session) in [("alice-g", "alice-s"), ("bob-g", "bob-s")] {
        apply(
            &mut db,
            Write::StartGenerationForOwner {
                caller_id: if session == "bob-s" { "bob" } else { "alice" }.into(),
                id: generation.into(),
                session_id: session.into(),
                prompt: "sensitive".into(),
                snapshot: "{}".into(),
            },
        )
        .unwrap();
    }
    assert_eq!(
        read_history(&mut db, "alice", "alice-s".into(), 10, None)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        read_generation(&mut db, "alice", "alice-g".into())
            .unwrap()
            .prompt,
        "sensitive"
    );
    for session in ["bob-s", "legacy", "unknown"] {
        assert_eq!(
            read_history(&mut db, "alice", session.into(), 10, None),
            Err(StorageError::AccessDenied)
        );
    }
    db.execute("INSERT INTO generations(id,session_id,prompt,snapshot,state) VALUES('legacy-g','legacy','legacy','{}','created')", []).unwrap();
    for generation in ["bob-g", "legacy-g", "unknown"] {
        assert_eq!(
            read_generation(&mut db, "alice", generation.into()),
            Err(StorageError::AccessDenied)
        );
    }
    assert_eq!(
        read_history(&mut db, "alice", "alice-s".into(), 10, Some("bob-g")),
        Err(StorageError::Missing)
    );
    assert_eq!(
        read_history(&mut db, "alice", "alice-s".into(), 10, Some("legacy-g")),
        Err(StorageError::Missing)
    );
    assert_eq!(
        read_history(&mut db, "bob", "bob-s".into(), 10, None)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        read_generation(&mut db, "bob", "bob-g".into())
            .unwrap()
            .prompt,
        "sensitive"
    );
}

#[test]
fn obsolete_read_api_is_always_denied() {
    let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    assert!(matches!(
        worker.query_generation("g".into()),
        Err(StorageError::AccessDenied)
    ));
    assert!(matches!(
        worker.query_history("s".into(), 10),
        Err(StorageError::AccessDenied)
    ));
    assert!(matches!(
        worker.query_history_after("s".into(), 10, None),
        Err(StorageError::AccessDenied)
    ));
    worker.shutdown().unwrap();
}
#[test]
fn foreign_key_and_transaction() {
    let mut db = db();
    assert!(apply(
        &mut db,
        Write::StartGenerationForOwner {
            caller_id: "alice".into(),
            id: "g".into(),
            session_id: "missing".into(),
            prompt: "p".into(),
            snapshot: "s".into()
        }
    )
    .is_err());
    let n: i64 = db
        .query_row("SELECT count(*) FROM generations", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}
#[test]
fn checkpoint_sequence_and_terminal() {
    let mut db = db();
    start(&mut db);
    let write = |n: &str| Write::Checkpoint {
        generation_id: "g".into(),
        seq: n.parse().unwrap(),
        text: "x".into(),
    };
    assert_eq!(apply(&mut db, write("2")), Err(StorageError::Conflict));
    assert_eq!(apply(&mut db, write("1")), Ok(Receipt::Committed));
    assert_eq!(apply(&mut db, write("1")), Err(StorageError::Conflict));
    apply(
        &mut db,
        Write::Finish {
            generation_id: "g".into(),
            status: Terminal::Cancelled,
        },
    )
    .unwrap();
    assert_eq!(apply(&mut db, write("2")), Err(StorageError::Conflict));
}
#[test]
fn operation_record_deduplicates_metadata_not_external_effect() {
    let mut db = db();
    let write = |f: &str| Write::ReserveOperation {
        caller_id: "c".into(),
        operation_id: "o".into(),
        fingerprint: f.into(),
    };
    assert_eq!(apply(&mut db, write("a")), Ok(Receipt::Committed));
    assert_eq!(
        apply(&mut db, write("a")),
        Ok(Receipt::ExistingOperation {
            state: "accepted".into()
        })
    );
    assert_eq!(apply(&mut db, write("b")), Err(StorageError::Conflict));
}
#[test]
fn worker_returns_committed_receipt() {
    let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    let result = worker
        .submit(Write::CreateSessionOnce {
            caller_id: "alice".into(),
            operation_id: "session-create".into(),
            id: "s".into(),
        })
        .unwrap();
    assert_eq!(result.recv().unwrap(), Ok(Receipt::Committed));
    worker.shutdown().unwrap();
}
#[test]
fn oversize_rejected_before_enqueue() {
    let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    assert!(matches!(
        worker.submit(Write::CreateSession {
            id: "a".repeat(129)
        }),
        Err(StorageError::InvalidInput)
    ));
    worker.shutdown().unwrap();
}
#[test]
fn durable_reopen_and_idempotent_local_effect() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("drm-storage-{}-{unique}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    struct Temp(std::path::PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Temp(dir.clone());
    let path = dir.join("test.sqlite");
    let worker = StorageWorker::start(path.clone()).unwrap();
    let once = |id: &str| Write::CreateSessionOnce {
        caller_id: "caller".into(),
        operation_id: "op".into(),
        id: id.into(),
    };
    assert_eq!(
        worker.submit(once("s")).unwrap().recv().unwrap(),
        Ok(Receipt::Committed)
    );
    worker
        .submit(Write::StartGenerationForOwner {
            caller_id: "caller".into(),
            id: "g".into(),
            session_id: "s".into(),
            prompt: "hello".into(),
            snapshot: "{} test".into(),
        })
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    for n in 1..=12 {
        worker
            .submit(Write::Checkpoint {
                generation_id: "g".into(),
                seq: n.to_string().parse().unwrap(),
                text: n.to_string(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
    }
    worker.shutdown().unwrap();
    let worker = StorageWorker::start(path).unwrap();
    assert_eq!(
        worker.submit(once("s")).unwrap().recv().unwrap(),
        Ok(Receipt::ExistingOperation {
            state: "succeeded".into()
        })
    );
    assert_eq!(
        worker.submit(once("other")).unwrap().recv().unwrap(),
        Err(StorageError::Conflict)
    );
    let record = worker
        .query_generation_owned("caller".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(record.prompt, "hello");
    assert_eq!(record.text, "123456789101112");
    assert_eq!(record.persisted_seq, "12".parse().unwrap());
    assert_eq!(record.state, GenerationState::Streaming); // historical, not live worker state
    worker.shutdown().unwrap();
}
#[test]
fn empty_or_excessive_checkpoint_rejected() {
    let invalid = Write::Checkpoint {
        generation_id: "g".into(),
        seq: "1".parse().unwrap(),
        text: String::new(),
    };
    assert_eq!(invalid.validate(), Err(StorageError::InvalidInput));
    let invalid = Write::Checkpoint {
        generation_id: "g".into(),
        seq: "65537".parse().unwrap(),
        text: "x".into(),
    };
    assert_eq!(invalid.validate(), Err(StorageError::InvalidInput));
}
#[test]
fn migrates_existing_history_and_reads_next_page_by_index() {
    let path = std::env::temp_dir().join(format!("drm-history-v1-{}.sqlite3", std::process::id()));
    let mut old = Connection::open(&path).unwrap();
    old.execute_batch(SCHEMA).unwrap();
    old.execute("INSERT INTO schema_migrations VALUES(1,?1)", [SCHEMA])
        .unwrap();
    old.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    old.pragma_update(None, "user_version", 1).unwrap();
    let tx = old.transaction().unwrap();
    tx.execute_batch("INSERT INTO sessions(id) VALUES('a'),('b')")
        .unwrap();
    for n in 0..101 {
        for session in ["a", "b"] {
            tx.execute("INSERT INTO generations(id,session_id,prompt,snapshot,state) VALUES(?1,?2,'p','s','created')", params![format!("{session}-{n}"),session]).unwrap();
        }
    }
    tx.commit().unwrap();
    drop(old);
    let mut migrated = open(path.clone()).unwrap();
    // Pre-v3 rows remain unowned after migration and cannot be read.
    assert_eq!(
        read_history(&mut migrated, "alice", "a".into(), 100, None),
        Err(StorageError::AccessDenied)
    );
    assert_eq!(
        read_history(&mut migrated, "bob", "b".into(), 100, None),
        Err(StorageError::AccessDenied)
    );
    let owner: Option<String> = migrated
        .query_row("SELECT owner_id FROM sessions WHERE id='a'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(owner, None);
    // Migration grants no owner to existing sessions. An explicitly
    // owned session can still use the indexed pagination path.
    apply(
        &mut migrated,
        Write::CreateSessionOnce {
            caller_id: "alice".into(),
            operation_id: "new-session".into(),
            id: "owned".into(),
        },
    )
    .unwrap();
    for n in 0..101 {
        apply(
            &mut migrated,
            Write::StartGenerationForOwner {
                caller_id: "alice".into(),
                id: format!("owned-{n}"),
                session_id: "owned".into(),
                prompt: "p".into(),
                snapshot: "s".into(),
            },
        )
        .unwrap();
    }
    let page = read_history(&mut migrated, "alice", "owned".into(), 100, None).unwrap();
    assert_eq!(page.len(), 100);
    assert_eq!(page[99].generation_id, "owned-99");
    let next = read_history(
        &mut migrated,
        "alice",
        "owned".into(),
        100,
        Some("owned-99"),
    )
    .unwrap();
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].generation_id, "owned-100");
    assert_eq!(
        read_history(&mut migrated, "alice", "owned".into(), 100, Some("b-99")),
        Err(StorageError::Missing)
    );
    let plan:String = migrated.query_row("EXPLAIN QUERY PLAN SELECT id,state,persisted_seq,bytes_written FROM generations WHERE session_id=?1 AND rowid>?3 ORDER BY rowid LIMIT ?2",params!["a",100,0],|r|r.get(3)).unwrap();
    assert!(
        plan.contains("SEARCH") && plan.contains("generations_by_session"),
        "{plan}"
    );
    drop(migrated);
    drop(open(path.clone()).unwrap());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn history_lists_generations_in_order_with_bounds() {
    let mut db = db();
    start(&mut db);
    apply(
        &mut db,
        Write::StartGenerationForOwner {
            caller_id: "alice".into(),
            id: "g2".into(),
            session_id: "s".into(),
            prompt: "second".into(),
            snapshot: "{}".into(),
        },
    )
    .unwrap();
    apply(
        &mut db,
        Write::Checkpoint {
            generation_id: "g".into(),
            seq: "1".parse().unwrap(),
            text: "ab".into(),
        },
    )
    .unwrap();
    apply(
        &mut db,
        Write::Finish {
            generation_id: "g2".into(),
            status: Terminal::Completed,
        },
    )
    .unwrap();
    let entries = read_history(&mut db, "alice", "s".into(), 10, None).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].generation_id, "g");
    assert_eq!(entries[0].state, GenerationState::Streaming);
    assert_eq!(entries[0].persisted_seq, "1".parse().unwrap());
    assert_eq!(entries[0].bytes_written, 2);
    assert_eq!(entries[1].generation_id, "g2");
    assert_eq!(entries[1].state, GenerationState::Completed);
    assert_eq!(entries[1].persisted_seq, Sequence::ZERO);
    assert_eq!(
        read_history(&mut db, "alice", "s".into(), 1, None)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        read_history(&mut db, "alice", "missing".into(), 10, None),
        Err(StorageError::AccessDenied)
    );
    assert_eq!(
        read_history(&mut db, "alice", "s".into(), 0, None),
        Err(StorageError::InvalidInput)
    );
    assert_eq!(
        read_history(&mut db, "alice", "s".into(), MAX_HISTORY + 1, None),
        Err(StorageError::InvalidInput)
    );
}
#[test]
fn storage_rejects_control_characters_in_ids_and_history_cursors() {
    let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    assert!(matches!(
        worker.submit(Write::CreateSession {
            id: "bad\nname".into()
        }),
        Err(StorageError::InvalidInput)
    ));
    assert!(matches!(
        worker.query_history_after_owned("alice".into(), "s".into(), 10, Some("bad\nname".into())),
        Err(StorageError::InvalidInput)
    ));
    assert!(matches!(
        worker.query_generation_owned("alice".into(), "bad\u{0000}id".into()),
        Err(StorageError::InvalidInput)
    ));
    worker.shutdown().unwrap();
}

#[test]
fn worker_query_history_roundtrip() {
    let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    worker
        .submit(Write::CreateSessionOnce {
            caller_id: "alice".into(),
            operation_id: "session-create".into(),
            id: "s".into(),
        })
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    worker
        .submit(Write::StartGenerationForOwner {
            caller_id: "alice".into(),
            id: "g".into(),
            session_id: "s".into(),
            prompt: "p".into(),
            snapshot: "{}".into(),
        })
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    let entries = worker
        .query_history_owned("alice".into(), "s".into(), 100)
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].generation_id, "g");
    let record = worker
        .query_generation_owned("alice".into(), "g".into())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(record.prompt, "p");
    assert_eq!(
        worker
            .query_history_owned("bob".into(), "s".into(), 10)
            .unwrap()
            .recv()
            .unwrap(),
        Err(StorageError::AccessDenied)
    );
    assert_eq!(
        worker
            .query_generation_owned("bob".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap(),
        Err(StorageError::AccessDenied)
    );
    assert!(matches!(
        worker.query_history_owned("alice".into(), "s".into(), 0),
        Err(StorageError::InvalidInput)
    ));
    worker.shutdown().unwrap();
}

fn start_two_generations(db: &mut Connection) {
    apply(
        db,
        Write::CreateSessionOnce {
            caller_id: "alice".into(),
            operation_id: "start-session".into(),
            id: "s".into(),
        },
    )
    .unwrap();
    for (id, prompt) in [("g1", "first"), ("g2", "second")] {
        apply(
            db,
            Write::StartGenerationForOwner {
                caller_id: "alice".into(),
                id: id.into(),
                session_id: "s".into(),
                prompt: prompt.into(),
                snapshot: "{}".into(),
            },
        )
        .unwrap();
        apply(
            db,
            Write::Checkpoint {
                generation_id: id.into(),
                seq: "1".parse().unwrap(),
                text: format!("{prompt}-reply"),
            },
        )
        .unwrap();
        apply(
            db,
            Write::Finish {
                generation_id: id.into(),
                status: Terminal::Completed,
            },
        )
        .unwrap();
    }
}

#[test]
fn batch_read_returns_all_owned_records_in_request_order() {
    let mut db = db();
    start_two_generations(&mut db);
    let records =
        read_generations_batch(&mut db, "alice", &["g2".to_owned(), "g1".to_owned()]).unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].id, "g2");
    assert_eq!(records[0].prompt, "second");
    assert_eq!(records[0].text, "second-reply");
    assert_eq!(records[0].state, GenerationState::Completed);
    assert_eq!(records[1].id, "g1");
    assert_eq!(records[1].prompt, "first");
    assert_eq!(records[1].text, "first-reply");
}

#[test]
fn batch_read_fail_closed_on_foreign_missing_and_invalid_ids() {
    let mut db = db();
    start_two_generations(&mut db);
    // Foreign caller: entire batch rejected.
    assert_eq!(
        read_generations_batch(&mut db, "bob", &["g1".to_owned()]),
        Err(StorageError::AccessDenied)
    );
    // Missing id mixed with valid: entire batch rejected.
    assert_eq!(
        read_generations_batch(
            &mut db,
            "alice",
            &["g1".to_owned(), "nonexistent".to_owned()],
        ),
        Err(StorageError::AccessDenied)
    );
    // Empty batch.
    assert_eq!(
        read_generations_batch(&mut db, "alice", &[]),
        Err(StorageError::InvalidInput)
    );
    // Invalid id (control character).
    assert_eq!(
        read_generations_batch(&mut db, "alice", &["bad\nid".to_owned()]),
        Err(StorageError::InvalidInput)
    );
    // Over-limit batch.
    let too_many: Vec<String> = (0..200).map(|n| format!("g{n}")).collect();
    assert_eq!(
        read_generations_batch(&mut db, "alice", &too_many),
        Err(StorageError::InvalidInput)
    );
}

#[test]
fn worker_batch_read_roundtrip_and_cross_owner_denied() {
    let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    worker
        .submit(Write::CreateSessionOnce {
            caller_id: "alice".into(),
            operation_id: "session-create".into(),
            id: "s".into(),
        })
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    for (id, prompt) in [("g1", "first"), ("g2", "second")] {
        worker
            .submit(Write::StartGenerationForOwner {
                caller_id: "alice".into(),
                id: id.into(),
                session_id: "s".into(),
                prompt: prompt.into(),
                snapshot: "{}".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        worker
            .submit(Write::Checkpoint {
                generation_id: id.into(),
                seq: "1".parse().unwrap(),
                text: format!("{prompt}-reply"),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        worker
            .submit(Write::Finish {
                generation_id: id.into(),
                status: Terminal::Completed,
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
    }
    let records = worker
        .query_generations_batch_owned("alice".into(), vec!["g1".into(), "g2".into()])
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].id, "g1");
    assert_eq!(records[0].text, "first-reply");
    assert_eq!(records[1].id, "g2");
    assert_eq!(records[1].text, "second-reply");
    // Cross-owner batch is denied.
    assert_eq!(
        worker
            .query_generations_batch_owned("bob".into(), vec!["g1".into()])
            .unwrap()
            .recv()
            .unwrap(),
        Err(StorageError::AccessDenied)
    );
    // Invalid input rejected at the worker boundary.
    assert!(matches!(
        worker.query_generations_batch_owned("alice".into(), vec![]),
        Err(StorageError::InvalidInput)
    ));
    assert!(matches!(
        worker.query_generations_batch_owned("alice".into(), vec!["bad\u{0000}id".into()]),
        Err(StorageError::InvalidInput)
    ));
    worker.shutdown().unwrap();
}

/// Measured baseline-vs-batch comparison for the N+1 history read pattern.
/// Creates `N` completed generations, then measures wall-clock latency for
/// N individual `query_generation_owned` round-trips vs one
/// `query_generations_batch_owned` round-trip. Round-trip counts are
/// deterministic from the worker queue structure: baseline = N queue
/// round-trips, batch = 1. At the composition level each
/// `submit_process_generation` performs two storage round-trips (ownership
/// pre-check + execute read), so the full-stack baseline is 2N vs 1.
#[test]
fn batch_read_measured_vs_baseline() {
    const N: usize = 24; // matches local_wire::MAX_HISTORY
    let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    worker
        .submit(Write::CreateSessionOnce {
            caller_id: "alice".into(),
            operation_id: "bench-session".into(),
            id: "s".into(),
        })
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    let mut ids = Vec::with_capacity(N);
    for n in 0..N {
        let id = format!("bench-{n}");
        ids.push(id.clone());
        worker
            .submit(Write::StartGenerationForOwner {
                caller_id: "alice".into(),
                id: id.clone(),
                session_id: "s".into(),
                prompt: format!("prompt-{n}"),
                snapshot: "{}".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        worker
            .submit(Write::Checkpoint {
                generation_id: id.clone(),
                seq: "1".parse().unwrap(),
                text: format!("reply-{n}"),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        worker
            .submit(Write::Finish {
                generation_id: id,
                status: Terminal::Completed,
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
    }

    // Warm-up: ensure the worker thread and SQLite page cache are hot.
    let _ = worker
        .query_generation_owned("alice".into(), ids[0].clone())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();

    // Baseline: N individual round-trips.
    let baseline_start = std::time::Instant::now();
    for id in &ids {
        let record = worker
            .query_generation_owned("alice".into(), id.clone())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(record.id, *id);
    }
    let baseline_elapsed = baseline_start.elapsed();

    // Batch: 1 round-trip for all N IDs.
    let batch_start = std::time::Instant::now();
    let records = worker
        .query_generations_batch_owned("alice".into(), ids.clone())
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    let batch_elapsed = batch_start.elapsed();
    assert_eq!(records.len(), N);

    // Report measured evidence. Round trips are deterministic: N vs 1.
    eprintln!(
        "MEASURE batch_read n={N} baseline_round_trips={N} batch_round_trips=1 \
         baseline_latency_us={} batch_latency_us={} speedup={:.2}x",
        baseline_elapsed.as_micros(),
        batch_elapsed.as_micros(),
        baseline_elapsed.as_secs_f64() / batch_elapsed.as_secs_f64().max(f64::EPSILON),
    );

    // Correctness: batch returns identical records in request order.
    for (n, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("bench-{n}"));
        assert_eq!(record.prompt, format!("prompt-{n}"));
        assert_eq!(record.text, format!("reply-{n}"));
    }
    worker.shutdown().unwrap();
}

mod migration_fault_tests {
    use crate::db::{open, APPLICATION_ID, SCHEMA};
    use rusqlite::Connection;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    fn create_v1(path: &Path) {
        let db = Connection::open(path).unwrap();
        db.execute_batch(SCHEMA).unwrap();
        db.execute("INSERT INTO schema_migrations VALUES(1,?1)", [SCHEMA])
            .unwrap();
        db.execute("INSERT INTO sessions(id) VALUES('legacy')", [])
            .unwrap();
        db.execute(
            "INSERT INTO generations(id,session_id,prompt,snapshot,state) VALUES('g','legacy','preserved','{}','created')",
            [],
        )
        .unwrap();
        db.pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
    }

    fn query_i64(db: &Connection, sql: &str) -> i64 {
        db.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn assert_rolled_back_v1(path: &Path) {
        let db = Connection::open(path).unwrap();
        assert_eq!(query_i64(&db, "PRAGMA user_version"), 1);
        assert_eq!(query_i64(&db, "SELECT count(*) FROM schema_migrations"), 1);
        assert_eq!(
            query_i64(
                &db,
                "SELECT count(*) FROM schema_migrations WHERE version=1"
            ),
            1
        );
        assert_eq!(
            query_i64(
                &db,
                "SELECT count(*) FROM sqlite_schema WHERE name='generations_by_session'"
            ),
            0
        );
        assert_eq!(
            query_i64(
                &db,
                "SELECT count(*) FROM pragma_table_info('sessions') WHERE name='owner_id'"
            ),
            0
        );
        assert_eq!(
            query_i64(
                &db,
                "SELECT count(*) FROM generations WHERE id='g' AND prompt='preserved'"
            ),
            1
        );
        let check: String = db
            .query_row("PRAGMA quick_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(check, "ok");
    }

    fn assert_retry_migrates_without_data_loss(path: PathBuf) {
        let db = open(path).unwrap();
        assert_eq!(query_i64(&db, "PRAGMA user_version"), 3);
        assert_eq!(query_i64(&db, "SELECT count(*) FROM schema_migrations"), 3);
        assert_eq!(
            query_i64(
                &db,
                "SELECT count(*) FROM sqlite_schema WHERE name='generations_by_session'"
            ),
            1
        );
        assert_eq!(
            query_i64(
                &db,
                "SELECT count(*) FROM pragma_table_info('sessions') WHERE name='owner_id'"
            ),
            1
        );
        assert_eq!(
            query_i64(
                &db,
                "SELECT count(*) FROM generations WHERE id='g' AND prompt='preserved'"
            ),
            1
        );
        let owner: Option<String> = db
            .query_row(
                "SELECT owner_id FROM sessions WHERE id='legacy'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(owner, None);
    }

    fn assert_kill_rolls_back(point: i64) {
        let root =
            std::env::temp_dir().join(format!("drm-migration-kill-{}-{point}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir(&root).unwrap();
        let path = root.join("history.sqlite3");
        let marker = root.join("fault-reached");
        create_v1(&path);

        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "--nocapture",
                "tests::migration_fault_tests::migration_kill_child",
            ])
            .env("DRM_TEST_MIGRATION_DB", &path)
            .env("DRM_TEST_MIGRATION_FAULT_AFTER", point.to_string())
            .env("DRM_TEST_MIGRATION_MARKER", &marker)
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !marker.exists() {
            if let Some(status) = child.try_wait().unwrap() {
                panic!("migration child exited before fault point {point}: {status}");
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("migration child did not reach fault point {point}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            std::fs::read_to_string(&marker).unwrap(),
            format!("{point}\n")
        );
        child
            .kill()
            .expect("kill child inside migration transaction");
        assert!(!child.wait().unwrap().success());

        assert_rolled_back_v1(&path);
        assert_retry_migrates_without_data_loss(path);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "child-only migration fault fixture"]
    fn migration_kill_child() {
        let path = std::env::var_os("DRM_TEST_MIGRATION_DB").unwrap();
        drop(open(PathBuf::from(path)).unwrap());
    }

    #[test]
    fn kill_after_v2_rolls_back_and_preserves_v1_data() {
        assert_kill_rolls_back(2);
    }

    #[test]
    fn kill_after_v3_before_commit_rolls_back_and_preserves_v1_data() {
        assert_kill_rolls_back(3);
    }
}
