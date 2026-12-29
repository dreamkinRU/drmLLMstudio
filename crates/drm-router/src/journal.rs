//! Routing journal: append-only JSON-lines record of routing decisions.
//!
//! drmAIcu equivalent is `data/router/journal.jsonl` with SEC-02 redaction.
//! Here the journal stores counters and redacted error codes only — never
//! credentials; [`scrub`] removes secret material from free text before write.

use std::io::Write;

use crate::credentials::redact_text;
use crate::error::RouterError;
use crate::matrix::TaskKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Completed,
    Failed,
    Cancelled,
    NoProvider,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::NoProvider => "no_provider",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AttemptRecord {
    pub provider: String,
    pub ok: bool,
    /// Redacted error code (never a message containing secrets).
    pub error: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JournalEntry {
    pub ts: u64,
    pub request_id: String,
    pub task: TaskKind,
    pub model: String,
    pub provider: Option<String>,
    pub outcome: Outcome,
    pub attempts: Vec<AttemptRecord>,
    pub latency_ms: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cost_usd: f64,
}

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

impl JournalEntry {
    /// One JSON object per line (JSONL). Only structured, redacted fields.
    pub fn to_json_line(&self) -> String {
        let attempts: Vec<String> = self
            .attempts
            .iter()
            .map(|a| {
                let error = match a.error {
                    Some(code) => format!("\"{}\"", esc(code)),
                    None => "null".to_owned(),
                };
                format!(
                    "{{\"provider\":\"{}\",\"ok\":{},\"error\":{}}}",
                    esc(&a.provider),
                    a.ok,
                    error
                )
            })
            .collect();
        format!(
            "{{\"ts\":{},\"request_id\":\"{}\",\"task\":\"{}\",\"model\":\"{}\",\"provider\":{},\"outcome\":\"{}\",\"attempts\":[{}],\"latency_ms\":{},\"prompt_tokens\":{},\"completion_tokens\":{},\"cost_usd\":{}}}\n",
            self.ts,
            esc(&self.request_id),
            self.task.as_str(),
            esc(&self.model),
            match &self.provider {
                Some(p) => format!("\"{}\"", esc(p)),
                None => "null".to_owned(),
            },
            self.outcome.as_str(),
            attempts.join(","),
            self.latency_ms,
            self.prompt_tokens,
            self.completion_tokens,
            self.cost_usd
        )
    }
}

/// Scrub secret material out of a journal line before it is persisted.
pub fn scrub(line: &str, secrets: &[&str]) -> String {
    redact_text(line, secrets)
}

pub trait JournalSink {
    fn append(&mut self, line: &str) -> Result<(), RouterError>;
}

/// File/appender-backed journal (one JSONL record per line).
pub struct WriterJournal<W: Write> {
    pub sink: W,
}

impl<W: Write> JournalSink for WriterJournal<W> {
    fn append(&mut self, line: &str) -> Result<(), RouterError> {
        self.sink
            .write_all(line.as_bytes())
            .and_then(|_| self.sink.write_all(b"\n"))
            .map_err(|_| RouterError::JournalIo)
    }
}

/// In-memory journal for tests and embedding.
#[derive(Default)]
pub struct MemoryJournal {
    pub lines: Vec<String>,
}

impl JournalSink for MemoryJournal {
    fn append(&mut self, line: &str) -> Result<(), RouterError> {
        self.lines.push(line.to_owned());
        Ok(())
    }
}

/// Shared in-memory journal: the router owns one handle, tests keep another.
#[derive(Clone, Default)]
pub struct SharedMemoryJournal {
    lines: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl SharedMemoryJournal {
    pub fn lines(&self) -> Vec<String> {
        self.lines.lock().map(|l| l.clone()).unwrap_or_default()
    }
}

impl JournalSink for SharedMemoryJournal {
    fn append(&mut self, line: &str) -> Result<(), RouterError> {
        self.lines
            .lock()
            .map_err(|_| RouterError::JournalIo)?
            .push(line.to_owned());
        Ok(())
    }
}
