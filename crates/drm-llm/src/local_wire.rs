//! Bounded, single-stream protocol for the explicitly unprotected local resident
//! worker. Not a DRMF or release-trust claim. A terminal is ordered after all
//! deltas on this stream; the host checks the generation and exact watermark.
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

pub const VERSION: u32 = 2;
pub const MAX_FRAME: usize = 1024 * 1024;
pub const MAX_HISTORY: usize = 24;
pub const MAX_PROMPT_BYTES: usize = 128 * 1024;
pub const MAX_SYSTEM_PROMPT_BYTES: usize = 8 * 1024;

/// Reasoning reservation enforced by the native resident decoder on recognized
/// compatible Qwen templates: once half of the per-turn output budget is spent
/// inside an unclosed reasoning block, the decoder force-closes the block so the
/// remaining budget can still produce a final answer. The wire carries no budget
/// knob (`deny_unknown_fields`), so this is a shared contract value, not
/// wire-level enforcement; only the native side enforces it.
pub const THINKING_BUDGET_DIVISOR: u32 = 2;

/// Half of the per-turn output budget reserved for the final answer.
pub fn thinking_budget(output_tokens: u32) -> u32 {
    output_tokens / THINKING_BUDGET_DIVISOR
}

/// Resident-path model file identity: an Ollama content-addressed blob name
/// (`sha256-<64 hex>`) or a `.gguf` extension. The host remains the single
/// authority for content validation; this is only the shared file-name rule
/// used by host selection and both worker layout checks.
pub fn is_resident_model_file_name(name: &str) -> bool {
    if let Some(digest) = name.strip_prefix("sha256-") {
        return digest.len() == 64 && digest.bytes().all(|c| c.is_ascii_hexdigit());
    }
    std::path::Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gguf"))
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SamplingParams {
    pub temperature: f32,
    pub top_k: u32,
    pub top_p: f32,
    pub repeat_penalty: f32,
}

impl Default for SamplingParams {
    /// Defaults are byte-compatible with the previously hardcoded sampler
    /// chain `temp(0.7) + dist(0)`: top_k=0 (disabled), top_p=1.0 (disabled),
    /// repeat_penalty=1.0 (identity). Existing hosts that do not send sampling
    /// params produce identical generation behavior.
    fn default() -> Self {
        Self {
            temperature: 0.7,
            top_k: 0,
            top_p: 1.0,
            repeat_penalty: 1.0,
        }
    }
}

impl SamplingParams {
    pub fn valid(&self) -> bool {
        self.temperature.is_finite()
            && (0.0..=2.0).contains(&self.temperature)
            && self.top_k <= 256
            && self.top_p.is_finite()
            && (0.0..=1.0).contains(&self.top_p)
            && self.repeat_penalty.is_finite()
            && (0.0..=2.0).contains(&self.repeat_penalty)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub user: String,
    pub assistant: String,
}

/// Per-turn policy. Model defaults preserve the previous decode path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseMode {
    #[default]
    ModelDefault,
    Fast,
}

/// Keep final content, not internal reasoning, in future inference context.
/// The original SQLite record remains unchanged and accessible in history.
/// Answer recovery never fabricates: an unclosed reasoning block (token-limit
/// reasoning-only turn) or an empty answer yields `None`.
pub fn assistant_context(raw: &str) -> Option<&str> {
    let leading = raw.trim_start();
    let answer = if leading.starts_with("<think>") {
        leading.split_once("</think>")?.1.trim()
    } else if let Some(rest) = leading.strip_prefix("</think>") {
        // The model closed an empty reasoning block without an opening tag;
        // recover only the final content that follows the closing tag.
        rest.trim()
    } else {
        leading.trim_end()
    };
    (!answer.is_empty()).then_some(answer)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Generate {
        id: u64,
        prompt: String,
        history: Vec<Turn>,
        #[serde(default)]
        response_mode: ResponseMode,
        #[serde(default)]
        system_prompt: Option<String>,
        #[serde(default)]
        sampling: Option<SamplingParams>,
    },
}

impl Request {
    pub fn valid(&self) -> bool {
        match self {
            Self::Generate {
                id,
                prompt,
                history,
                system_prompt,
                sampling,
                ..
            } => {
                *id != 0
                    && !prompt.trim().is_empty()
                    && history.len() <= MAX_HISTORY
                    && system_prompt.as_ref().is_none_or(|s| {
                        !s.is_empty()
                            && s.len() <= MAX_SYSTEM_PROMPT_BYTES
                            && !s.chars().any(char::is_control)
                    })
                    && sampling.as_ref().is_none_or(SamplingParams::valid)
                    && history
                        .iter()
                        .all(|t| !t.user.is_empty() && !t.assistant.is_empty())
                    && history
                        .iter()
                        .try_fold(prompt.len(), |n, t| {
                            n.checked_add(t.user.len())?.checked_add(t.assistant.len())
                        })
                        .is_some_and(|n| n <= MAX_PROMPT_BYTES)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Loading {
        report: String,
    },
    Ready {
        version: u32,
        report: String,
    },
    Delta {
        id: u64,
        seq: u64,
        text: String,
    },
    Metrics {
        id: u64,
        report: String,
    },
    Terminal {
        id: u64,
        through: u64,
        error: Option<String>,
    },
    Fatal {
        error: String,
    },
}

/// Per-turn fencing for the host. A terminal is valid only after the exact
/// contiguous sequence already handed to durable storage.
pub struct TurnGate {
    id: u64,
    seq: u64,
    bytes: usize,
}

impl TurnGate {
    pub fn new(id: u64) -> io::Result<Self> {
        if id == 0 {
            return Err(invalid("zero local generation identity"));
        }
        Ok(Self {
            id,
            seq: 0,
            bytes: 0,
        })
    }

    pub fn delta(&mut self, id: u64, seq: u64, text: &str) -> io::Result<()> {
        if id != self.id
            || self.seq.checked_add(1) != Some(seq)
            || text.is_empty()
            || text.len() > 64 * 1024
        {
            return Err(invalid("local generation delta identity or order"));
        }
        let bytes = self
            .bytes
            .checked_add(text.len())
            .filter(|n| *n <= MAX_FRAME)
            .ok_or_else(|| invalid("local generation output limit"))?;
        self.seq = seq;
        self.bytes = bytes;
        Ok(())
    }

    pub fn terminal(&self, id: u64, through: u64) -> io::Result<()> {
        if id != self.id || through != self.seq || through == 0 {
            return Err(invalid("local generation terminal watermark"));
        }
        Ok(())
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn send<T: Serialize>(out: &mut impl Write, value: &T) -> io::Result<()> {
    let bytes = serde_json::to_vec(value).map_err(|_| invalid("local worker encode"))?;
    if bytes.is_empty() || bytes.len() > MAX_FRAME {
        return Err(invalid("local worker frame length"));
    }
    out.write_all(&(bytes.len() as u32).to_le_bytes())?;
    out.write_all(&bytes)?;
    out.flush()
}

pub fn receive<T: for<'de> Deserialize<'de>>(input: &mut impl Read) -> io::Result<Option<T>> {
    let mut size = [0u8; 4];
    // EOF between frames is normal; truncation inside a frame is fatal.
    if input.read(&mut size[..1])? == 0 {
        return Ok(None);
    }
    input.read_exact(&mut size[1..])?;
    let n = u32::from_le_bytes(size) as usize;
    if n == 0 || n > MAX_FRAME {
        return Err(invalid("local worker frame length"));
    }
    let mut bytes = vec![0; n];
    input.read_exact(&mut bytes)?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| invalid("local worker decode"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resident_model_file_name_accepts_gguf_and_ollama_blob() {
        assert!(is_resident_model_file_name("model.gguf"));
        assert!(is_resident_model_file_name("MODEL.GGUF"));
        assert!(is_resident_model_file_name(&format!(
            "sha256-{}",
            "a".repeat(64)
        )));
        assert!(!is_resident_model_file_name(&format!(
            "sha256-{}",
            "a".repeat(63)
        )));
        assert!(!is_resident_model_file_name(&format!(
            "sha256-{}",
            "g".repeat(64)
        )));
        assert!(!is_resident_model_file_name("sha256-not-a-digest"));
        assert!(!is_resident_model_file_name("model.bin"));
        assert!(!is_resident_model_file_name(".gguf"));
        assert!(!is_resident_model_file_name("model."));
        assert!(!is_resident_model_file_name(""));
    }
    #[test]
    fn bounded_stream_round_trip_and_truncation() {
        let v = Request::Generate {
            id: 2,
            prompt: "Привет".into(),
            response_mode: ResponseMode::Fast,
            history: vec![Turn {
                user: "a".into(),
                assistant: "b".into(),
            }],
            system_prompt: None,
            sampling: None,
        };
        assert!(v.valid());
        let mut bytes = Vec::new();
        send(&mut bytes, &v).unwrap();
        assert_eq!(receive::<Request>(&mut bytes.as_slice()).unwrap(), Some(v));
        assert!(receive::<Request>(&mut &bytes[..bytes.len() - 1]).is_err());
        let oversized = u32::MAX.to_le_bytes();
        assert!(receive::<Request>(&mut oversized.as_slice()).is_err());
        let mut empty: &[u8] = &[];
        assert!(receive::<Request>(&mut empty).unwrap().is_none());
    }
    #[test]
    fn history_uses_final_reply_without_reasoning() {
        assert_eq!(
            assistant_context("  <think>analysis</think> final"),
            Some("final")
        );
        assert_eq!(assistant_context("<think>unfinished"), None);
        assert_eq!(assistant_context("<think></think>  "), None);
        assert_eq!(assistant_context("</think>final"), Some("final"));
        assert_eq!(assistant_context("  </think>\n\nfinal"), Some("final"));
        assert_eq!(assistant_context("</think>"), None);
        assert_eq!(assistant_context("</think>  \n"), None);
        assert_eq!(
            assistant_context("ordinary answer"),
            Some("ordinary answer")
        );
        assert_eq!(assistant_context(""), None);
    }
    #[test]
    fn older_request_defaults_to_model_policy() {
        let wire = r#"{"type":"generate","id":1,"prompt":"hi","history":[]}"#;
        let v: Request = serde_json::from_str(wire).unwrap();
        assert!(matches!(
            v,
            Request::Generate {
                response_mode: ResponseMode::ModelDefault,
                ..
            }
        ));
    }
    #[test]
    fn rejects_wrong_owner_duplicate_gap_and_early_terminal() {
        let mut gate = TurnGate::new(4).unwrap();
        assert!(gate.terminal(4, 0).is_err());
        assert!(gate.delta(3, 1, "wrong generation").is_err());
        assert!(gate.delta(4, 2, "gap").is_err());
        gate.delta(4, 1, "hello").unwrap();
        assert!(gate.delta(4, 1, "duplicate").is_err());
        assert!(gate.terminal(5, 1).is_err());
        assert!(gate.terminal(4, 2).is_err());
        gate.terminal(4, 1).unwrap();
    }
    #[test]
    fn invalid_identity_and_excess_history() {
        let zero = Request::Generate {
            id: 0,
            prompt: "a".into(),
            history: vec![],
            response_mode: ResponseMode::ModelDefault,
            system_prompt: None,
            sampling: None,
        };
        assert!(!zero.valid());
        let huge = Request::Generate {
            id: 1,
            prompt: "a".repeat(MAX_PROMPT_BYTES + 1),
            history: vec![],
            response_mode: ResponseMode::ModelDefault,
            system_prompt: None,
            sampling: None,
        };
        assert!(!huge.valid());
    }

    #[test]
    fn older_wire_without_sampling_defaults_to_compatible_values() {
        let wire = r#"{"type":"generate","id":1,"prompt":"hi","history":[]}"#;
        let v: Request = serde_json::from_str(wire).unwrap();
        match &v {
            Request::Generate {
                system_prompt,
                sampling,
                ..
            } => {
                assert!(system_prompt.is_none());
                assert!(sampling.is_none());
            }
        }
        assert!(v.valid());
    }

    #[test]
    fn sampling_params_validation_bounds() {
        let valid = SamplingParams::default();
        assert!(valid.valid());
        assert!(SamplingParams {
            temperature: 0.0,
            top_k: 0,
            top_p: 0.0,
            repeat_penalty: 0.0,
        }
        .valid());
        assert!(SamplingParams {
            temperature: 2.0,
            top_k: 256,
            top_p: 1.0,
            repeat_penalty: 2.0,
        }
        .valid());
        // Out of bounds.
        assert!(!SamplingParams {
            temperature: 2.1,
            ..Default::default()
        }
        .valid());
        assert!(!SamplingParams {
            temperature: -0.1,
            ..Default::default()
        }
        .valid());
        assert!(!SamplingParams {
            top_k: 257,
            ..Default::default()
        }
        .valid());
        assert!(!SamplingParams {
            top_p: 1.1,
            ..Default::default()
        }
        .valid());
        assert!(!SamplingParams {
            repeat_penalty: 2.1,
            ..Default::default()
        }
        .valid());
        // NaN/infinite rejected.
        assert!(!SamplingParams {
            temperature: f32::NAN,
            ..Default::default()
        }
        .valid());
        assert!(!SamplingParams {
            top_p: f32::INFINITY,
            ..Default::default()
        }
        .valid());
    }

    #[test]
    fn system_prompt_validation_bounds() {
        let base = |sp: Option<String>| Request::Generate {
            id: 1,
            prompt: "hi".into(),
            history: vec![],
            response_mode: ResponseMode::ModelDefault,
            system_prompt: sp,
            sampling: None,
        };
        assert!(base(None).valid());
        assert!(base(Some("You are helpful.".into())).valid());
        // Empty system prompt rejected (use None instead).
        assert!(!base(Some(String::new())).valid());
        // Control characters rejected.
        assert!(!base(Some("bad\nprompt".into())).valid());
        // Over-limit rejected.
        assert!(!base(Some("x".repeat(MAX_SYSTEM_PROMPT_BYTES + 1))).valid());
        // At limit accepted.
        assert!(base(Some("x".repeat(MAX_SYSTEM_PROMPT_BYTES))).valid());
    }

    #[test]
    fn request_with_sampling_round_trips() {
        let v = Request::Generate {
            id: 1,
            prompt: "hi".into(),
            history: vec![],
            response_mode: ResponseMode::ModelDefault,
            system_prompt: Some("Be concise.".into()),
            sampling: Some(SamplingParams {
                temperature: 0.5,
                top_k: 40,
                top_p: 0.9,
                repeat_penalty: 1.1,
            }),
        };
        assert!(v.valid());
        let mut bytes = Vec::new();
        send(&mut bytes, &v).unwrap();
        assert_eq!(receive::<Request>(&mut bytes.as_slice()).unwrap(), Some(v));
    }
}
