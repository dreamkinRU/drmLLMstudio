//! drm-obs — порт core.obs + core.alerts из drmAIcu (OBS-01 / R-123).
//!
//! Потокобезопасное хранилище структурированных событий с retention,
//! счётчики/gauges, redaction секретных полей, correlation IDs и
//! движок алертов по правилам (пользовательские + builtin по префиксу).
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_EVENTS: usize = 1000;
pub const MAX_EVENT_AGE_SEC: u64 = 6 * 3600;
pub const MAX_COUNTERS: usize = 500;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }
}

impl std::str::FromStr for Level {
    type Err = ObsError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "info" => Ok(Level::Info),
            "warn" => Ok(Level::Warn),
            "error" => Ok(Level::Error),
            _ => Err(ObsError::InvalidLevel),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsEvent {
    pub seq: u64,
    pub ts_unix_ms: u64,
    pub kind: String,
    pub level: Level,
    pub correlation_id: String,
    pub message: String,
    pub fields: HashMap<String, serde_json::Value>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CmpOp {
    Gt,
    Lt,
    Ge,
    Le,
}

impl CmpOp {
    fn test(self, value: f64, threshold: f64) -> bool {
        match self {
            CmpOp::Gt => value > threshold,
            CmpOp::Lt => value < threshold,
            CmpOp::Ge => value >= threshold,
            CmpOp::Le => value <= threshold,
        }
    }
}

impl std::str::FromStr for CmpOp {
    type Err = ObsError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "gt" => Ok(CmpOp::Gt),
            "lt" => Ok(CmpOp::Lt),
            "ge" => Ok(CmpOp::Ge),
            "le" => Ok(CmpOp::Le),
            _ => Err(ObsError::InvalidOp),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warn,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warn => "warn",
            Severity::Critical => "critical",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlertRule {
    pub name: String,
    pub metric: String,
    /// Оператор сравнения на wire: "gt" | "lt" | "ge" | "le".
    pub op: String,
    pub threshold: f64,
    pub severity: Severity,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveAlert {
    pub name: String,
    pub metric: String,
    pub op: String,
    pub threshold: f64,
    pub value: f64,
    pub severity: Severity,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertCheck {
    pub ok: bool,
    pub active: Vec<ActiveAlert>,
    pub checked: usize,
    pub at_unix_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ObsError {
    InvalidLevel,
    InvalidOp,
    InvalidCorrelationId,
    InvalidMetric,
    Poisoned,
}

fn is_secret_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    [
        "password",
        "passwd",
        "token",
        "secret",
        "api_key",
        "apikey",
        "api-key",
        "authorization",
        "credential",
    ]
    .iter()
    .any(|p| k.contains(p))
}

pub fn redact_value(key: &str, value: &serde_json::Value) -> serde_json::Value {
    if is_secret_key(key) {
        return serde_json::Value::String("***".into());
    }
    match value {
        serde_json::Value::String(s) => {
            if is_secret_key(key) {
                serde_json::Value::String("***".into())
            } else {
                redact_text(s).into()
            }
        }
        other => other.clone(),
    }
}

/// Простая redaction: маскирует значения после 'key=' / 'key:' для известных секретных слов.
pub fn redact_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let window = &lower[i..];
        let mut matched = false;
        for key in [
            "password",
            "passwd",
            "token",
            "secret",
            "api_key",
            "apikey",
            "authorization",
            "credential",
        ] {
            if window.starts_with(key) {
                // ищем '=' или ':' после ключа
                let mut j = i + key.len();
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'_' || bytes[j] == b'-')
                {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'=' || bytes[j] == b':') {
                    out.push_str(&text[i..=j]);
                    let mut k = j + 1;
                    while k < bytes.len()
                        && bytes[k] != b' '
                        && bytes[k] != b'\n'
                        && bytes[k] != b','
                        && bytes[k] != b'"'
                    {
                        k += 1;
                    }
                    out.push_str("***");
                    i = k;
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

pub fn new_correlation_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:016x}", nanos)
}

pub fn valid_correlation_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSnapshot {
    pub uptime_sec: u64,
    pub counters: HashMap<String, f64>,
    pub gauges: HashMap<String, f64>,
    pub events_len: usize,
}

struct State {
    events: VecDeque<ObsEvent>,
    counters: HashMap<String, f64>,
    gauges: HashMap<String, f64>,
    seq: u64,
    started: SystemTime,
}

/// Потокобезопасное хранилище событий и метрик (порт ObsStore из drmAIcu).
#[derive(Clone)]
pub struct ObsStore {
    state: Arc<Mutex<State>>,
    max_events: usize,
    max_event_age_sec: u64,
}

impl Default for ObsStore {
    fn default() -> Self {
        Self::new(MAX_EVENTS, MAX_EVENT_AGE_SEC)
    }
}

impl ObsStore {
    pub fn new(max_events: usize, max_event_age_sec: u64) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                events: VecDeque::new(),
                counters: HashMap::new(),
                gauges: HashMap::new(),
                seq: 0,
                started: SystemTime::now(),
            })),
            max_events,
            max_event_age_sec,
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, State>, ObsError> {
        self.state.lock().map_err(|_| ObsError::Poisoned)
    }

    fn prune(&self, state: &mut State, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.max_event_age_sec * 1000);
        while let Some(front) = state.events.front() {
            if front.ts_unix_ms < cutoff {
                state.events.pop_front();
            } else {
                break;
            }
        }
        while state.events.len() > self.max_events {
            state.events.pop_front();
        }
    }

    pub fn emit(
        &self,
        kind: &str,
        message: &str,
        level: Level,
        correlation_id: Option<&str>,
        fields: HashMap<String, serde_json::Value>,
    ) -> Result<ObsEvent, ObsError> {
        let cid = match correlation_id {
            Some(c) if !valid_correlation_id(c) => return Err(ObsError::InvalidCorrelationId),
            Some(c) => c.to_string(),
            None => new_correlation_id(),
        };
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let mut state = self.lock()?;
        state.seq += 1;
        let redacted: HashMap<String, serde_json::Value> = fields
            .into_iter()
            .map(|(k, v)| (k.clone(), redact_value(&k, &v)))
            .collect();
        let event = ObsEvent {
            seq: state.seq,
            ts_unix_ms: now_ms,
            kind: kind.to_string(),
            level,
            correlation_id: cid,
            message: message.to_string(),
            fields: redacted,
        };
        state.events.push_back(event.clone());
        self.prune(&mut state, now_ms);
        Ok(event)
    }

    pub fn incr(&self, metric: &str, delta: f64) -> Result<(), ObsError> {
        if metric.is_empty() || metric.len() > 128 {
            return Err(ObsError::InvalidMetric);
        }
        let mut state = self.lock()?;
        if state.counters.len() >= MAX_COUNTERS && !state.counters.contains_key(metric) {
            return Err(ObsError::InvalidMetric);
        }
        let entry = state.counters.entry(metric.to_string()).or_insert(0.0);
        *entry += delta;
        Ok(())
    }

    pub fn set_gauge(&self, metric: &str, value: f64) -> Result<(), ObsError> {
        if metric.is_empty() || metric.len() > 128 {
            return Err(ObsError::InvalidMetric);
        }
        self.lock()?.gauges.insert(metric.to_string(), value);
        Ok(())
    }

    pub fn events(&self, limit: usize) -> Result<Vec<ObsEvent>, ObsError> {
        let state = self.lock()?;
        let n = limit.min(state.events.len());
        Ok(state.events.iter().rev().take(n).cloned().collect())
    }

    pub fn snapshot(&self) -> Result<MetricsSnapshot, ObsError> {
        let state = self.lock()?;
        let uptime = state.started.elapsed().map(|d| d.as_secs()).unwrap_or(0);
        Ok(MetricsSnapshot {
            uptime_sec: uptime,
            counters: state.counters.clone(),
            gauges: state.gauges.clone(),
            events_len: state.events.len(),
        })
    }
}

/// Builtin-алерты по префиксу счётчиков (порт R-183 из drmAIcu).
pub const BUILTIN_RULES: &[(&str, &str, CmpOp, f64, Severity)] = &[
    (
        "cloud-free-tier-exhausted",
        "router.quota.hard_stop",
        CmpOp::Gt,
        0.0,
        Severity::Critical,
    ),
    (
        "failover-chain-exhausted",
        "router.failover.exhausted",
        CmpOp::Gt,
        0.0,
        Severity::Critical,
    ),
];

pub fn check_alerts(store: &ObsStore, rules: &[AlertRule]) -> Result<AlertCheck, ObsError> {
    let snap = store.snapshot()?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut active = Vec::new();
    let mut checked = 0;
    for rule in rules.iter().filter(|r| r.enabled) {
        checked += 1;
        let value = snap
            .counters
            .get(&rule.metric)
            .or_else(|| snap.gauges.get(&rule.metric))
            .copied();
        let Some(value) = value else { continue };
        let Ok(op) = rule.op.parse::<CmpOp>() else {
            continue;
        };
        if op.test(value, rule.threshold) {
            active.push(ActiveAlert {
                name: rule.name.clone(),
                metric: rule.metric.clone(),
                op: rule.op.clone(),
                threshold: rule.threshold,
                value,
                severity: rule.severity.clone(),
                builtin: false,
            });
        }
    }
    // Builtin: префикс-матч по ключам counters (key == prefix или prefix + ':...').
    for (name, prefix, op, threshold, severity) in BUILTIN_RULES {
        for (key, value) in &snap.counters {
            if key != prefix && !key.starts_with(&format!("{prefix}:")) {
                continue;
            }
            if (*op).test(*value, *threshold) {
                active.push(ActiveAlert {
                    name: name.to_string(),
                    metric: key.clone(),
                    op: format!("{op:?}").to_lowercase(),
                    threshold: *threshold,
                    value: *value,
                    severity: severity.clone(),
                    builtin: true,
                });
            }
        }
    }
    Ok(AlertCheck {
        ok: true,
        active,
        checked,
        at_unix_ms: now_ms,
    })
}
