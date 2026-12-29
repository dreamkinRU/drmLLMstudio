//! Routing journal: JSONL shape, redaction, sink behavior.

use drm_router::journal::{
    scrub, AttemptRecord, JournalEntry, JournalSink, MemoryJournal, Outcome, SharedMemoryJournal,
    WriterJournal,
};
use drm_router::matrix::TaskKind;

fn entry() -> JournalEntry {
    JournalEntry {
        ts: 1_700_000_000,
        request_id: "req-9".to_owned(),
        task: TaskKind::Chat,
        model: "llama-local".to_owned(),
        provider: Some("ollama".to_owned()),
        outcome: Outcome::Completed,
        attempts: vec![AttemptRecord {
            provider: "ollama".to_owned(),
            ok: true,
            error: None,
        }],
        latency_ms: 42,
        prompt_tokens: 10,
        completion_tokens: 5,
        cost_usd: 0.001,
    }
}

#[test]
fn json_line_is_single_line_with_all_fields() {
    let line = entry().to_json_line();
    assert!(line.ends_with('\n'));
    assert_eq!(line.matches('\n').count(), 1);
    for needle in [
        "\"ts\":1700000000",
        "\"request_id\":\"req-9\"",
        "\"task\":\"chat\"",
        "\"model\":\"llama-local\"",
        "\"provider\":\"ollama\"",
        "\"outcome\":\"completed\"",
        "\"attempts\":[{\"provider\":\"ollama\",\"ok\":true,\"error\":null}]",
        "\"latency_ms\":42",
        "\"prompt_tokens\":10",
        "\"completion_tokens\":5",
        "\"cost_usd\":0.001",
    ] {
        assert!(line.contains(needle), "missing {needle} in {line}");
    }
}

#[test]
fn json_escaping_handles_quotes_and_control_chars() {
    let mut e = entry();
    e.request_id = "a\"b\\c\nd".to_owned();
    let line = e.to_json_line();
    assert!(line.contains("\"request_id\":\"a\\\"b\\\\c\\nd\""));
    assert_eq!(line.matches('\n').count(), 1, "raw newline must be escaped");
}

#[test]
fn null_provider_when_no_hop_accepted() {
    let mut e = entry();
    e.provider = None;
    e.outcome = Outcome::NoProvider;
    let line = e.to_json_line();
    assert!(line.contains("\"provider\":null"));
    assert!(line.contains("\"outcome\":\"no_provider\""));
}

#[test]
fn memory_and_shared_journals_collect_lines() {
    let mut mem = MemoryJournal::default();
    mem.append("{}\n").unwrap();
    assert_eq!(mem.lines.len(), 1);
    let shared = SharedMemoryJournal::default();
    let handle = shared.clone();
    let mut boxed: Box<dyn JournalSink> = Box::new(shared);
    boxed.append("{}\n").unwrap();
    assert_eq!(handle.lines(), vec!["{}\n".to_owned()]);
}

#[test]
fn writer_journal_appends_jsonl_to_sink() {
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut w = WriterJournal { sink: &mut buf };
        w.append("{\"a\":1}").unwrap();
    }
    assert_eq!(String::from_utf8(buf).unwrap(), "{\"a\":1}\n");
}

#[test]
fn scrub_redaction_in_journal_lines() {
    let line = entry().to_json_line();
    let out = scrub(&line, &["llama-local"]);
    assert!(!out.contains("llama-local"));
    assert!(out.contains("[redacted]"));
}
