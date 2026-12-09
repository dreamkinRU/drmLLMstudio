use drm_composition::durable_chat::{ChatError, DurableChat};
use drm_contracts::{dto::Delta, GenerationState, Sequence};
use drm_storage::{StorageWorker, Terminal, Write};
use std::path::PathBuf;

fn database() -> StorageWorker {
    let db = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
    db.submit(Write::CreateSession { id: "s".into() })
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
        .query_generation("g".into())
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
        .query_generation("g".into())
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
        .query_generation("g".into())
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
