//! Provider profiles and the transport-agnostic adapter contract.
//!
//! Covers the drmAIcu provider families: local servers (Ollama, LM Studio,
//! Strata, Bionic) and cloud APIs (Groq, OpenRouter, Gemini, HuggingFace,
//! Together, generic OpenAI-compatible). Adapters here are stub contracts:
//! deterministic, no network, no real keys.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use drm_contracts::GenerationState;

use crate::credentials::Secret;
use crate::error::RouterError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tier {
    Local,
    Cloud,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderKind {
    Ollama,
    LmStudio,
    Strata,
    Bionic,
    Cloud,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloudVendor {
    Groq,
    OpenRouter,
    Gemini,
    HuggingFace,
    Together,
    Generic,
}

impl CloudVendor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Groq => "groq",
            Self::OpenRouter => "openrouter",
            Self::Gemini => "gemini",
            Self::HuggingFace => "huggingface",
            Self::Together => "together",
            Self::Generic => "generic",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProviderProfile {
    pub id: String,
    pub kind: ProviderKind,
    pub vendor: Option<CloudVendor>,
    pub base_url: String,
    pub tier: Tier,
    pub streaming: bool,
    pub context_limit: u32,
    pub credential: Option<Secret>,
}

impl ProviderProfile {
    pub fn local(id: &str, kind: ProviderKind, base_url: &str, context_limit: u32) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            vendor: None,
            base_url: base_url.to_owned(),
            tier: Tier::Local,
            streaming: true,
            context_limit,
            credential: None,
        }
    }

    pub fn cloud(
        id: &str,
        vendor: CloudVendor,
        base_url: &str,
        context_limit: u32,
        credential: Option<Secret>,
    ) -> Self {
        Self {
            id: id.to_owned(),
            kind: ProviderKind::Cloud,
            vendor: Some(vendor),
            base_url: base_url.to_owned(),
            tier: Tier::Cloud,
            streaming: true,
            context_limit,
            credential,
        }
    }

    pub fn ollama(id: &str, base_url: &str) -> Self {
        Self::local(id, ProviderKind::Ollama, base_url, 128 * 1024)
    }

    pub fn lm_studio(id: &str, base_url: &str) -> Self {
        Self::local(id, ProviderKind::LmStudio, base_url, 128 * 1024)
    }

    pub fn strata(id: &str, base_url: &str) -> Self {
        Self::local(id, ProviderKind::Strata, base_url, 32 * 1024)
    }

    pub fn bionic(id: &str, base_url: &str) -> Self {
        Self::local(id, ProviderKind::Bionic, base_url, 32 * 1024)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChatRequest {
    pub model: String,
    pub prompt: String,
    pub max_tokens: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

impl Usage {
    pub fn total_tokens(&self) -> u64 {
        self.prompt_tokens + self.completion_tokens
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StreamEvent {
    Delta {
        seq: u64,
        text: String,
    },
    Done {
        state: GenerationState,
        usage: Usage,
    },
    Error {
        code: &'static str,
        message: String,
    },
}

/// Cooperative cancellation handle shared between the router and the stream.
#[derive(Clone, Debug, Default)]
pub struct CancelToken {
    flag: Arc<std::sync::atomic::AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(std::sync::atomic::Ordering::SeqCst)
    }
}

pub type ChatStream = Box<dyn Iterator<Item = Result<StreamEvent, RouterError>> + Send>;

/// Adapter contract: a provider endpoint that can stream chat completions.
/// Implementations must never log credentials and must honor the cancel token.
pub trait ProviderAdapter: Send + Sync {
    fn profile(&self) -> &ProviderProfile;
    /// Begin a stream. Immediate failures (auth, quota preflight, connect) are
    /// returned here and are the ones eligible for failover.
    fn stream_chat(
        &self,
        request: &ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatStream, RouterError>;
}

/// Deterministic scripted step for stub adapters.
#[derive(Clone, Debug)]
pub enum StubStep {
    /// Emit the given deltas, then a terminal `Done` with this usage.
    Deltas(Vec<String>, Usage),
    /// Fail immediately with this error (failover-eligible).
    Fail(RouterError),
}

/// Stub adapter: replays a script, performs no network calls, holds no keys.
pub struct StubAdapter {
    profile: ProviderProfile,
    steps: Mutex<VecDeque<StubStep>>,
}

impl StubAdapter {
    pub fn new(profile: ProviderProfile, steps: Vec<StubStep>) -> Self {
        Self {
            profile,
            steps: Mutex::new(steps.into()),
        }
    }

    /// Convenience: an adapter that always answers with the same deltas.
    pub fn responder(profile: ProviderProfile, deltas: Vec<String>, usage: Usage) -> Self {
        Self::new(profile, vec![StubStep::Deltas(deltas, usage)])
    }
}

impl ProviderAdapter for StubAdapter {
    fn profile(&self) -> &ProviderProfile {
        &self.profile
    }

    fn stream_chat(
        &self,
        _request: &ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatStream, RouterError> {
        let step = self
            .steps
            .lock()
            .map_err(|_| RouterError::InvalidConfig("stub_lock_poisoned"))?
            .pop_front();
        match step {
            None => Err(RouterError::ProviderUnavailable),
            Some(StubStep::Fail(err)) => Err(err),
            Some(StubStep::Deltas(deltas, usage)) => Ok(Box::new(StubStream {
                pending: deltas.into_iter(),
                seq: 0,
                usage,
                cancel: cancel.clone(),
                finished: false,
            })),
        }
    }
}

struct StubStream {
    pending: std::vec::IntoIter<String>,
    seq: u64,
    usage: Usage,
    cancel: CancelToken,
    finished: bool,
}

impl Iterator for StubStream {
    type Item = Result<StreamEvent, RouterError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self.cancel.is_cancelled() {
            self.finished = true;
            return Some(Ok(StreamEvent::Done {
                state: GenerationState::Cancelled,
                usage: self.usage,
            }));
        }
        match self.pending.next() {
            Some(text) => {
                let seq = self.seq;
                self.seq += 1;
                Some(Ok(StreamEvent::Delta { seq, text }))
            }
            None => {
                self.finished = true;
                Some(Ok(StreamEvent::Done {
                    state: GenerationState::Completed,
                    usage: self.usage,
                }))
            }
        }
    }
}
