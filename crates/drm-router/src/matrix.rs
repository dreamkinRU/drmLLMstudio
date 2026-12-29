//! Model matrix: task -> model routing table with live stats.
//!
//! Port of drmAIcu `core/router/matrix.py` (R-050): in-memory lookup, local-first
//! scoring, capability/VRAM/quota filters, `record_result` keeps success-rate and
//! latency stats. Cloud candidates are considered only when `allow_cloud`.

use std::collections::HashMap;

use crate::provider::Tier;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TaskKind {
    Chat,
    Code,
    Reasoning,
    Vision,
    Tools,
    Summarize,
    LongContext,
    Fast,
}

impl TaskKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Code => "code",
            Self::Reasoning => "reasoning",
            Self::Vision => "vision",
            Self::Tools => "tools",
            Self::Summarize => "summarize",
            Self::LongContext => "long_context",
            Self::Fast => "fast",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskSpec {
    pub kind: TaskKind,
    pub context_tokens: u64,
    pub requires_vision: bool,
    pub requires_tools: bool,
}

impl TaskSpec {
    pub fn chat(context_tokens: u64) -> Self {
        Self {
            kind: TaskKind::Chat,
            context_tokens,
            requires_vision: false,
            requires_tools: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelEntry {
    pub model: String,
    pub provider: String,
    pub context_length: u32,
    pub vision: bool,
    pub tools: bool,
    pub vram_gb: Option<f64>,
    pub tier: Tier,
}

impl ModelEntry {
    pub fn local(model: &str, provider: &str, context_length: u32, vram_gb: f64) -> Self {
        Self {
            model: model.to_owned(),
            provider: provider.to_owned(),
            context_length,
            vision: false,
            tools: false,
            vram_gb: Some(vram_gb),
            tier: Tier::Local,
        }
    }

    pub fn cloud(model: &str, provider: &str, context_length: u32) -> Self {
        Self {
            model: model.to_owned(),
            provider: provider.to_owned(),
            context_length,
            vision: false,
            tools: false,
            vram_gb: None,
            tier: Tier::Cloud,
        }
    }

    pub fn with_vision(mut self) -> Self {
        self.vision = true;
        self
    }

    pub fn with_tools(mut self) -> Self {
        self.tools = true;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelStats {
    pub attempts: u64,
    pub successes: u64,
    pub total_latency_ms: u64,
    pub total_tokens: u64,
}

impl ModelStats {
    pub fn success_rate(&self) -> f64 {
        if self.attempts == 0 {
            1.0
        } else {
            self.successes as f64 / self.attempts as f64
        }
    }

    pub fn avg_latency_ms(&self) -> f64 {
        if self.attempts == 0 {
            0.0
        } else {
            self.total_latency_ms as f64 / self.attempts as f64
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Decision {
    pub provider: String,
    pub model: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default)]
pub struct Matrix {
    pub models: Vec<ModelEntry>,
    stats: HashMap<(String, String), ModelStats>,
}

impl Matrix {
    pub fn new(models: Vec<ModelEntry>) -> Self {
        Self {
            models,
            stats: HashMap::new(),
        }
    }

    pub fn stats(&self, provider: &str, model: &str) -> ModelStats {
        self.stats
            .get(&(provider.to_owned(), model.to_owned()))
            .copied()
            .unwrap_or_default()
    }

    /// In-memory lookup (no I/O): capability + context + VRAM filters, quota
    /// callback, then local-first scoring by success-rate and latency.
    /// Returns `None` when no eligible candidate exists.
    pub fn lookup(
        &self,
        task: &TaskSpec,
        allow_cloud: bool,
        quota_ok: &dyn Fn(&str) -> bool,
        vram_available_gb: Option<f64>,
    ) -> Option<Decision> {
        let eligible: Vec<&ModelEntry> = self
            .models
            .iter()
            .filter(|m| {
                m.context_length as u64 >= task.context_tokens
                    && (!task.requires_vision || m.vision)
                    && (!task.requires_tools || m.tools)
                    && quota_ok(&m.provider)
                    && match (m.tier, m.vram_gb, vram_available_gb) {
                        (Tier::Local, Some(need), Some(have)) => need <= have,
                        _ => true,
                    }
            })
            .collect();
        fn pick<'a>(matrix: &Matrix, candidates: Vec<&'a ModelEntry>) -> Option<&'a ModelEntry> {
            // Scoring: success-rate desc, latency asc (unknown = +inf), then
            // declaration order (earlier entry in the matrix wins ties).
            fn latency(stats: ModelStats) -> f64 {
                if stats.attempts == 0 {
                    f64::INFINITY
                } else {
                    stats.avg_latency_ms()
                }
            }
            candidates
                .into_iter()
                .enumerate()
                .min_by(|(ia, a), (ib, b)| {
                    let key = |i: usize, m: &ModelEntry| {
                        let s = matrix.stats(&m.provider, &m.model);
                        (-s.success_rate(), latency(s), i)
                    };
                    key(*ia, a)
                        .partial_cmp(&key(*ib, b))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(_, m)| m)
        }
        let locals: Vec<&ModelEntry> = eligible
            .iter()
            .copied()
            .filter(|m| m.tier == Tier::Local)
            .collect();
        if let Some(m) = pick(self, locals) {
            return Some(Decision {
                provider: m.provider.clone(),
                model: m.model.clone(),
                reason: "local-first".to_owned(),
            });
        }
        if allow_cloud {
            let clouds: Vec<&ModelEntry> = eligible
                .iter()
                .copied()
                .filter(|m| m.tier == Tier::Cloud)
                .collect();
            if let Some(m) = pick(self, clouds) {
                return Some(Decision {
                    provider: m.provider.clone(),
                    model: m.model.clone(),
                    reason: "cloud-opt-in".to_owned(),
                });
            }
        }
        None
    }

    /// Auto-update success-rate/attempts/latency/tokens after a routed request.
    pub fn record_result(
        &mut self,
        provider: &str,
        model: &str,
        ok: bool,
        latency_ms: u64,
        tokens: u64,
    ) {
        let key = (provider.to_owned(), model.to_owned());
        let entry = self.stats.entry(key).or_default();
        entry.attempts += 1;
        if ok {
            entry.successes += 1;
        }
        entry.total_latency_ms += latency_ms;
        entry.total_tokens += tokens;
    }
}
