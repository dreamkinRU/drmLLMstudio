//! Native engine candidate. No model file path or inference command is exposed.
//! This workspace must not be linked into the desktop or Core before launch trust
//! and native isolation acceptance. CI only initializes the pinned CPU backend.
#![forbid(unsafe_code)]
use llama_cpp_2::{
    context::params::LlamaContextParams,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{params::LlamaModelParams, LlamaChatMessage, LlamaModel},
    sampling::LlamaSampler,
    list_llama_ggml_backend_devices, LlamaBackendDeviceType,
};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Cpu,
    Vulkan { device_index: usize, layers: u32 },
}

#[derive(Debug, Clone, Copy)]
pub struct Profile {
    pub placement: Placement,
    pub context: u32,
    pub batch: u32,
    pub threads: u32,
    pub output_tokens: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    Profile,
    Backend,
    DeviceUnavailable,
    Context,
    Prompt,
    Decode,
    OutputLimit,
    InvalidUtf8,
}

impl Profile {
    pub fn validate(self) -> Result<Self, EngineError> {
        if !(128..=32768).contains(&self.context)
            || !(1..=512).contains(&self.batch)
            || self.batch > self.context
            || !(1..=256).contains(&self.threads)
            || !(1..=16384).contains(&self.output_tokens)
            || self.output_tokens >= self.context
            || matches!(self.placement, Placement::Vulkan { layers: 0 | 1025.., .. })
        {
            return Err(EngineError::Profile);
        }
        Ok(self)
    }

    fn context_params(self) -> LlamaContextParams {
        LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.context))
            .with_n_batch(self.batch)
            .with_n_ubatch(self.batch.min(128))
            .with_n_threads(self.threads as i32)
            .with_n_threads_batch(self.threads as i32)
    }
}

pub struct NativeBackend {
    backend: LlamaBackend,
}

impl NativeBackend {
    /// Explicit backend initialization only; no model, filesystem path or network.
    pub fn initialize() -> Result<Self, EngineError> {
        LlamaBackend::init()
            .map(|backend| Self { backend })
            .map_err(|_| EngineError::Backend)
    }

    pub fn gpu_offload_available(&self) -> bool {
        self.backend.supports_gpu_offload()
    }

    /// Exposed only for candidate parameter verification. Vulkan must select
    /// a real GGML Vulkan GPU by its session-local index, never a DXGI index.
    pub fn model_params(&self, profile: Profile) -> Result<LlamaModelParams, EngineError> {
        let p = profile.validate()?;
        match p.placement {
            Placement::Cpu => Ok(LlamaModelParams::default().with_n_gpu_layers(0)),
            Placement::Vulkan { device_index, layers } => {
                if !cfg!(feature = "vulkan") || !self.gpu_offload_available() {
                    return Err(EngineError::DeviceUnavailable);
                }
                let device = list_llama_ggml_backend_devices()
                    .into_iter()
                    .find(|d| d.index == device_index
                        && d.backend.eq_ignore_ascii_case("vulkan")
                        && matches!(d.device_type, LlamaBackendDeviceType::Gpu | LlamaBackendDeviceType::IntegratedGpu))
                    .ok_or(EngineError::DeviceUnavailable)?;
                LlamaModelParams::default()
                    .with_n_gpu_layers(layers)
                    .with_devices(&[device.index])
                    .map_err(|_| EngineError::DeviceUnavailable)
            }
        }
    }

    /// One-shot native admission against a trusted model. The isolated launcher
    /// must establish binary provenance and containment before invoking this.
    #[allow(dead_code)]
    fn decode_admitted(
        &self,
        model: &LlamaModel,
        profile: Profile,
        prompt: &str,
        generation_id: u64,
        admission: &admission::NativeAdmission,
    ) -> Result<Generation, EngineError> {
        let cancelled = admission
            .admit(generation_id)
            .map_err(|_| EngineError::Prompt)?;
        self.decode_candidate(model, profile, prompt, cancelled)
    }

    /// Type-checked decoder for an already admitted model. Deliberately private
    /// until a protected worker supplies the trusted model. No loading entrypoint.
    #[allow(dead_code)]
    fn decode_candidate(
        &self,
        model: &LlamaModel,
        profile: Profile,
        prompt: &str,
        cancelled: &AtomicBool,
    ) -> Result<Generation, EngineError> {
        self.decode_streaming(model, profile, prompt, cancelled, |_| Ok(()))
    }

    /// Internal streaming decoder for an already admitted model.
    #[allow(dead_code)]
    fn decode_streaming(
        &self, model: &LlamaModel, profile: Profile, prompt: &str,
        cancelled: &AtomicBool, emit: impl FnMut(&str) -> Result<(), EngineError>,
    ) -> Result<Generation, EngineError> {
        self.decode_conversation(model, profile, prompt, &[], None, None, None, cancelled, emit, |_| Ok(()))
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_conversation(
        &self,
        model: &LlamaModel,
        profile: Profile,
        prompt: &str,
        history: &[drm_llm::local_wire::Turn],
        response_mode: Option<drm_llm::local_wire::ResponseMode>,
        system_prompt: Option<&str>,
        sampling: Option<drm_llm::local_wire::SamplingParams>,
        cancelled: &AtomicBool,
        mut emit: impl FnMut(&str) -> Result<(), EngineError>,
        mut metrics: impl FnMut(&str) -> Result<(), EngineError>,
    ) -> Result<Generation, EngineError> {
        let p = profile.validate()?;
        if prompt.is_empty() || prompt.len() > 128 * 1024 {
            return Err(EngineError::Prompt);
        }
        if let Some(sp) = system_prompt {
            if sp.is_empty()
                || sp.len() > drm_llm::local_wire::MAX_SYSTEM_PROMPT_BYTES
                || sp.chars().any(char::is_control)
            {
                return Err(EngineError::Prompt);
            }
        }
        let sampling = sampling.unwrap_or_default();
        if !sampling.valid() {
            return Err(EngineError::Profile);
        }
        let start = Instant::now();
        if cancelled.load(Ordering::Acquire) {
            return Ok(Generation::cancelled(start.elapsed()));
        }
        // Render whole user/assistant pairs with the model's own template.
        // Oldest pairs are removed until the *tokenized* context fits.
        let mut history_used = history.len();
        let template = match model.chat_template(None) {
            Ok(template) => Some(template),
            Err(llama_cpp_2::ChatTemplateError::MissingTemplate) => None,
            Err(_) => return Err(EngineError::Prompt),
        };
        if template.is_none() { history_used = 0; }
        // Only the resident product path can opt in. Verify capability using
        // GGUF metadata plus the actual renderer result, never the filename.
        let qwen_architecture = model.meta_val_str("general.architecture")
            .is_ok_and(|v| is_qwen3_architecture(&v));
        let compatible_qwen = template.is_some() && response_mode.is_some()
            && qwen_architecture
            && model.meta_val_str("tokenizer.chat_template").is_ok_and(|v| v.contains("<think>") && v.contains("</think>"));
        let (tokens, mut implicit_reasoning, response_policy) = loop {
            let (mut formatted_prompt, parse_special) = if let Some(ref template) = template {
                let system_count = usize::from(system_prompt.is_some());
                let mut messages = Vec::with_capacity(history_used * 2 + 1 + system_count);
                if let Some(sp) = system_prompt {
                    messages.push(LlamaChatMessage::new("system".into(), sp.to_owned())
                        .map_err(|_| EngineError::Prompt)?);
                }
                for turn in &history[history.len()-history_used..] {
                    messages.push(LlamaChatMessage::new("user".into(), turn.user.clone())
                        .map_err(|_| EngineError::Prompt)?);
                    messages.push(LlamaChatMessage::new("assistant".into(), turn.assistant.clone())
                        .map_err(|_| EngineError::Prompt)?);
                }
                messages.push(LlamaChatMessage::new("user".into(), prompt.to_owned())
                    .map_err(|_| EngineError::Prompt)?);
                (model.apply_chat_template(template, &messages, true)
                    .map_err(|_| EngineError::Prompt)?, true)
            } else {
                (prompt.to_owned(), false)
            };
            let (implicit, policy) = if let Some(mode) = response_mode {
                resident_response_prompt(&mut formatted_prompt, compatible_qwen, mode)
            } else {
                (qwen_template_opens_thinking(&formatted_prompt, qwen_architecture), "model_default")
            };
            let tokens = model.vocab().tokenize(formatted_prompt.as_bytes(), true, parse_special);
            if cancelled.load(Ordering::Acquire) {
                return Ok(Generation::cancelled(start.elapsed()));
            }
            if !tokens.is_empty() && tokens.len().checked_add(p.output_tokens as usize)
                .is_some_and(|n| n <= p.context as usize) {
                break (tokens, implicit, policy);
            }
            if history_used == 0 { return Err(EngineError::Prompt); }
            history_used -= 1;
        };
        metrics(&format!("stage=prefill\nresponse_policy={response_policy}\nhistory_turns_used={history_used}\nhistory_turns_available={}\nprompt_tokens={}\n{}", history.len(), tokens.len(), placement_metrics(p)))?;
        let mut ctx = model.new_context(&self.backend, p.context_params())
            .map_err(|_| EngineError::Context)?;
        if cancelled.load(Ordering::Acquire) {
            return Ok(Generation::cancelled(start.elapsed()));
        }
        if tokens.len() + p.output_tokens as usize > ctx.n_ctx() as usize {
            return Err(EngineError::Context);
        }
        let mut batch = LlamaBatch::new(p.batch as usize, 1);
        let mut position = 0i32;
        // Chunk prefill, checking cancellation between native decode calls.
        for chunk in tokens.chunks(p.batch as usize) {
            if cancelled.load(Ordering::Acquire) {
                return Ok(Generation::cancelled(start.elapsed()));
            }
            batch.clear();
            for token in chunk {
                batch.add(*token, position, &[0], position as usize + 1 == tokens.len())
                    .map_err(|_| EngineError::Decode)?;
                position += 1;
            }
            ctx.decode(&mut batch).map_err(|_| EngineError::Decode)?;
        }
        let prefill = start.elapsed();
        // Greedy decoding is deterministic but tends to amplify repeated
        // thinking / low-probability completions in low-bit quantized models.
        // Use the native distribution sampler for conversational GGUF. The
        // sampler remains fully inside the one-shot admitted worker.
        // Sampling params default to the previously hardcoded chain
        // (temp(0.7) + dist(0)); non-default values add penalties/top_k/top_p
        // stages before temp. Default params produce a byte-identical chain.
        let mut sampler_stages: Vec<LlamaSampler> = Vec::with_capacity(5);
        if sampling.repeat_penalty != 1.0 {
            sampler_stages.push(LlamaSampler::penalties(
                model.n_vocab(),
                64,
                sampling.repeat_penalty,
                0.0,
                0.0,
            ));
        }
        if sampling.top_k > 0 {
            sampler_stages.push(LlamaSampler::top_k(sampling.top_k as i32));
        }
        if sampling.top_p < 1.0 {
            sampler_stages.push(LlamaSampler::top_p(sampling.top_p, 1));
        }
        sampler_stages.push(LlamaSampler::temp(sampling.temperature));
        sampler_stages.push(LlamaSampler::dist(0));
        let mut sampler = LlamaSampler::chain_simple(sampler_stages);
        let mut bytes = Vec::new();
        let mut emitted = 0usize;
        let mut generated = 0u32;
        let mut reason = Finish::TokenLimit;
        let mut first_token = None;
        let mut last_metrics = Instant::now();
        let mut recovery_tokens = std::collections::VecDeque::new();
        let mut recovery_attempted = false;
        let thinking_budget = p.output_tokens / 2;
        for _ in 0..p.output_tokens {
            if cancelled.load(Ordering::Acquire) {
                reason = Finish::Cancelled;
                break;
            }
            // The native streaming path uses response_mode=None; relying on
            // compatible_qwen would disable recovery entirely. Require both a
            // Qwen3-family architecture and observed unclosed reasoning bytes.
            // Make the check once to avoid scanning the growing buffer per token.
            if qwen_architecture && !recovery_attempted && generated >= thinking_budget {
                recovery_attempted = true;
                let text = String::from_utf8_lossy(&bytes);
                if should_recover_qwen_reasoning(qwen_architecture, generated, p.output_tokens, &text) {
                    let closing = model.vocab().tokenize(b"\n</think>\n\n", false, true);
                    if !closing.is_empty() && closing.len() + 1 < (p.output_tokens - generated) as usize {
                        recovery_tokens.extend(closing);
                    }
                }
            }
            let token = recovery_tokens.pop_front().unwrap_or_else(|| sampler.sample(&ctx, batch.n_tokens() - 1));
            sampler.accept(token);
            if model.vocab().is_eog(token) {
                reason = Finish::EndOfGeneration;
                break;
            }
            let piece = model.vocab().token_to_piece(token, false, None);
            if bytes.len().checked_add(piece.len()).is_none_or(|n| n > 1024 * 1024) {
                return Err(EngineError::OutputLimit);
            }
            bytes.extend_from_slice(&piece);
            // Some native chat templates already end in an opening think tag.
            // Normalize it into the saved/displayed reply only once, without
            // charging a generated token or duplicating a model-emitted tag.
            if !implicit_reasoning || normalize_reasoning_prefix(&mut bytes, false) {
                implicit_reasoning = false;
                if bytes.len() > 1024 * 1024 { return Err(EngineError::OutputLimit); }
                emit_utf8_prefix(&bytes, &mut emitted, &mut emit)?;
            }
            generated += 1;
            first_token.get_or_insert_with(|| start.elapsed());
            if generated == 1 || last_metrics.elapsed() >= Duration::from_millis(750) {
                let seconds = start.elapsed().saturating_sub(prefill).as_secs_f64();
                let rate = if seconds > 0.0 { generated as f64 / seconds } else { 0.0 };
                metrics(&format!("stage=decoding\nresponse_policy={response_policy}\nhistory_turns_used={history_used}\nhistory_turns_available={}\nprompt_tokens={}\ngenerated_tokens={generated}\nprefill_ms={}\nfirst_token_ms={}\ntokens_per_second={rate:.2}\n{}", history.len(), tokens.len(), prefill.as_millis(), first_token.unwrap_or_default().as_millis(), placement_metrics(p)))?;
                last_metrics = Instant::now();
            }
            if generated == p.output_tokens {
                break;
            }
            batch.clear();
            batch.add(token, position, &[0], true).map_err(|_| EngineError::Decode)?;
            position += 1;
            ctx.decode(&mut batch).map_err(|_| EngineError::Decode)?;
        }
        // A terminal partial UTF-8 token is an explicit error, never replacement text.
        // Cancellation may interrupt a multi-token UTF-8 character. Preserve only
        // the complete prefix already emitted; normal completion remains strict.
        if reason == Finish::Cancelled {
            bytes.truncate(emitted);
        } else if implicit_reasoning && !bytes.is_empty() {
            normalize_reasoning_prefix(&mut bytes, true);
            emit_utf8_prefix(&bytes, &mut emitted, &mut emit)?;
        }
        let text = String::from_utf8(bytes).map_err(|_| EngineError::InvalidUtf8)?;
        Ok(Generation { text, prompt_tokens: tokens.len(), generated_tokens: generated,
            prefill, first_token, elapsed: start.elapsed(), reason })
    }
}

fn is_qwen3_architecture(architecture: &str) -> bool {
    architecture.starts_with("qwen3")
}

/// The renderer may have already opened a reasoning section in Auto mode.
/// Only recognize the actual assistant suffix, not user-supplied earlier text.
fn qwen_template_opens_thinking(prompt: &str, qwen_architecture: bool) -> bool {
    const ASSISTANT: &str = "<|im_start|>assistant\n";
    qwen_architecture && prompt.rsplit_once(ASSISTANT)
        .is_some_and(|(_, tail)| tail.trim() == "<think>")
}

fn should_recover_qwen_reasoning(
    qwen_architecture: bool, generated: u32, total: u32, text: &str,
) -> bool {
    qwen_architecture && generated >= total / 2
        && text.trim_start().starts_with("<think>") && !text.contains("</think>")
}

/// Recognize the assistant suffix actually produced by a compatible Qwen
/// ChatML template. Fast mode pre-fills the empty reasoning block; it does not
/// change user text, force sampler tokens, or promise that the model complies.
fn resident_response_prompt(
    prompt: &mut String,
    compatible_qwen: bool,
    mode: drm_llm::local_wire::ResponseMode,
) -> (bool, &'static str) {
    use drm_llm::local_wire::ResponseMode;
    const ASSISTANT: &str = "<|im_start|>assistant\n";
    let boundary = prompt.rfind(ASSISTANT).map(|pos| pos + ASSISTANT.len());
    let suffix = boundary.map(|pos| prompt[pos..].trim());
    match mode {
        ResponseMode::ModelDefault => (
            compatible_qwen && suffix == Some("<think>"),
            "model_default",
        ),
        ResponseMode::Fast if compatible_qwen => match suffix {
            Some("") | Some("<think>") => {
                prompt.truncate(boundary.expect("recognized assistant boundary"));
                prompt.push_str("<think>\n\n</think>\n\n");
                (false, "fast_qwen")
            }
            Some(tail) if tail.starts_with("<think>")
                && tail.strip_prefix("<think>").is_some_and(|v| v.trim() == "</think>") =>
                (false, "fast_qwen"),
            _ => (false, "fast_unsupported"),
        },
        ResponseMode::Fast => (false, "fast_unsupported"),
    }
}

/// Delay the implicit prefix until the first real bytes distinguish an
/// explicit opening tag from ordinary reasoning. No output is fabricated on
/// a zero-token completion. Bytes remain the same for all other templates.
fn normalize_reasoning_prefix(bytes: &mut Vec<u8>, terminal: bool) -> bool {
    let candidate = String::from_utf8_lossy(bytes);
    let first = candidate.trim_start();
    if !terminal && first.len() < "<think>".len() && "<think>".starts_with(first)
        && bytes.len() < 128 {
        return false;
    }
    if !first.starts_with("<think>") {
        bytes.splice(..0, b"<think>\n".iter().copied());
    }
    true
}

#[cfg(test)]
mod resident_response_tests {
    use super::*;
    use drm_llm::local_wire::ResponseMode;
    #[test]
    fn fast_is_scoped_to_recognized_assistant_boundary() {
        let header = "user<|im_end|>\n<|im_start|>assistant\n";
        for tail in ["", "<think>\n", "<think>\n\n</think>\n\n"] {
            let mut input = format!("{header}{tail}");
            assert_eq!(resident_response_prompt(&mut input, true, ResponseMode::Fast), (false, "fast_qwen"));
            assert!(input.ends_with("<think>\n\n</think>\n\n"));
        }
        let mut unrelated = format!("{header}<think>\n");
        let before = unrelated.clone();
        assert_eq!(resident_response_prompt(&mut unrelated, false, ResponseMode::Fast), (false, "fast_unsupported"));
        assert_eq!(unrelated, before);
        assert_eq!(resident_response_prompt(&mut unrelated, true, ResponseMode::ModelDefault), (true, "model_default"));
        assert_eq!(unrelated, before);
        let mut unknown = "arbitrary template".to_string();
        assert_eq!(resident_response_prompt(&mut unknown, true, ResponseMode::Fast), (false, "fast_unsupported"));
    }
    #[test]
    fn qwen35_auto_prefix_is_recognized_from_rendered_template() {
        assert!(is_qwen3_architecture("qwen35"));
        assert!(is_qwen3_architecture("qwen3"));
        assert!(!is_qwen3_architecture("llama"));
        let rendered = "<|im_start|>user\nhello<|im_end|>\n<|im_start|>assistant\n<think>\n";
        assert!(qwen_template_opens_thinking(rendered, true));
        assert!(!qwen_template_opens_thinking(rendered, false));
        assert!(!qwen_template_opens_thinking("<|im_start|>assistant\n", true));
    }
    #[test]
    fn qwen_reasoning_recovery_is_half_budget_bounded_and_model_scoped() {
        let reasoning = "<think>still reasoning";
        assert!(!should_recover_qwen_reasoning(true, 127, 256, reasoning));
        assert!(should_recover_qwen_reasoning(true, 128, 256, reasoning));
        assert!(!should_recover_qwen_reasoning(false, 128, 256, reasoning));
        assert!(!should_recover_qwen_reasoning(true, 128, 256, "<think>done</think>answer"));
        assert!(!should_recover_qwen_reasoning(true, 128, 256, "plain answer"));
    }
    #[test]
    fn opening_tag_from_template_is_not_lost_or_duplicated() {
        let mut partial = b"<thi".to_vec();
        assert!(!normalize_reasoning_prefix(&mut partial, false));
        partial.extend_from_slice(b"nk>analysis");
        assert!(normalize_reasoning_prefix(&mut partial, false));
        assert_eq!(partial.as_slice(), b"<think>analysis");
        let mut implicit = b"analysis</think>answer".to_vec();
        assert!(normalize_reasoning_prefix(&mut implicit, false));
        assert_eq!(implicit.as_slice(), b"<think>\nanalysis</think>answer");
    }
}

// Retain only the incomplete suffix logically; the full buffer remains bounded
// by the existing output limit and is returned for fixture compatibility.
fn emit_utf8_prefix(
    bytes: &[u8],
    emitted: &mut usize,
    emit: &mut impl FnMut(&str) -> Result<(), EngineError>,
) -> Result<(), EngineError> {
    let tail = bytes.get(*emitted..).ok_or(EngineError::InvalidUtf8)?;
    let len = match std::str::from_utf8(tail) {
        Ok(_) => tail.len(),
        Err(error) if error.error_len().is_none() => error.valid_up_to(),
        Err(_) => return Err(EngineError::InvalidUtf8),
    };
    if len != 0 {
        let text = std::str::from_utf8(&tail[..len]).map_err(|_| EngineError::InvalidUtf8)?;
        emit(text)?;
        *emitted += len;
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Finish { EndOfGeneration, TokenLimit, Cancelled }

#[derive(Debug)]
pub struct Generation {
    pub text: String,
    pub prompt_tokens: usize,
    pub generated_tokens: u32,
    pub prefill: Duration,
    pub first_token: Option<Duration>,
    pub elapsed: Duration,
    pub reason: Finish,
}

impl Generation {
    fn cancelled(elapsed: Duration) -> Self {
        Self { text: String::new(), prompt_tokens: 0, generated_tokens: 0,
            prefill: Duration::ZERO, first_token: None, elapsed, reason: Finish::Cancelled }
    }
}

// One admitted generation owns its cancellation signal and wire identity.
#[allow(dead_code)]
#[derive(Debug)]
struct GenerationControl {
    id: u64,
    cancelled: AtomicBool,
}

#[allow(dead_code)]
impl GenerationControl {
    fn new(id: u64) -> Result<Self, EngineError> {
        if id == 0 {
            return Err(EngineError::Profile);
        }
        Ok(Self { id, cancelled: AtomicBool::new(false) })
    }

    fn cancel(&self, id: u64) -> Result<(), EngineError> {
        if self.id != id {
            return Err(EngineError::Profile);
        }
        self.cancelled.store(true, Ordering::Release);
        Ok(())
    }
}

// Generation metrics are produced by the native decoder, not estimated by
// counting UTF-8 fragments in the UI. The host reads only this bounded
// per-launch file in its own private staging directory.
fn placement_metrics(profile: Profile) -> String {
    let (backend, device, total, free, layers) = match profile.placement {
        Placement::Cpu => ("cpu", String::new(), 0usize, 0usize, 0u32),
        Placement::Vulkan {
            device_index,
            layers,
        } => {
            let device = list_llama_ggml_backend_devices()
                .into_iter()
                .find(|candidate| candidate.index == device_index);
            match device {
                Some(device) => (
                    "vulkan",
                    device
                        .name
                        .chars()
                        .filter(|ch| !ch.is_control() && *ch != '=')
                        .take(100)
                        .collect(),
                    device.memory_total,
                    device.memory_free,
                    layers,
                ),
                None => ("vulkan", String::new(), 0, 0, layers),
            }
        }
    };
    format!("backend={backend}\ndevice={device}\ngpu_total_bytes={total}\ngpu_free_bytes={free}\ngpu_layers_requested={layers}\n")
}

fn write_generation_metrics(profile: Profile, generation: &Generation) {
    let seconds = generation.elapsed.as_secs_f64();
    let rate = if seconds > 0.0 {
        generation.generated_tokens as f64 / seconds
    } else {
        0.0
    };
    let report = format!(
        "{}generated_tokens={}\nelapsed_ms={}\ntokens_per_second={rate:.2}\n",
        placement_metrics(profile), generation.generated_tokens,
        generation.elapsed.as_millis()
    );
    let _ = std::fs::write("generation-metrics.txt", report);
}

// The last successfully flushed text sequence is committed on the
// independent control stream; a failed write or flush is not a terminal.
#[allow(dead_code)]
fn write_drmf_terminal(
    control: &mut impl std::io::Write,
    generation_id: u64,
    through_sequence: u64,
    state: drm_llm::protocol::TerminalState,
) -> Result<(), drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError};
    write_frame(
        control,
        Channel::Control,
        &Frame::Control(Control::Terminal {
            generation_id,
            through_sequence,
            state,
        }),
    )?;
    control.flush().map_err(|_| ProtocolError::Io)
}

// The protected launcher must supply the admitted model and identity.
#[allow(dead_code)]
fn run_drmf_generation(
    engine: &NativeBackend,
    model: &LlamaModel,
    mut profile: Profile,
    admitted: &GenerationControl,
    command: drm_llm::protocol::Control,
    text: &mut impl std::io::Write,
    control: &mut impl std::io::Write,
) -> Result<(), drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError, TerminalState, MAX_TEXT_BYTES};
    let Control::Generate { generation_id, prompt, max_new_tokens } = command else {
        return Err(ProtocolError::InvalidControl);
    };
    if generation_id != admitted.id || max_new_tokens == 0 || max_new_tokens > profile.output_tokens {
        return Err(ProtocolError::InvalidIdentity);
    }
    profile.output_tokens = max_new_tokens;
    let mut sequence = 0u64;
    let mut transport_failed = false;
    #[cfg(windows)]
    local_acceptance_phase("decode_started");
    let result = engine.decode_streaming(model, profile, &prompt, &admitted.cancelled, |mut fragment| {
        while !fragment.is_empty() {
            let mut end = fragment.len().min(MAX_TEXT_BYTES);
            while !fragment.is_char_boundary(end) { end -= 1; }
            let next = sequence.checked_add(1).ok_or(EngineError::OutputLimit)?;
            if write_frame(text, Channel::Text, &Frame::Text {
                generation_id, sequence: next, text: fragment[..end].into(),
            }).is_err() || text.flush().is_err() {
                transport_failed = true;
                return Err(EngineError::Decode);
            }
            sequence = next;
            fragment = &fragment[end..];
        }
        Ok(())
    });
    #[cfg(windows)]
    local_acceptance_phase("decode_returned");
    if transport_failed { return Err(ProtocolError::Io); }
    if let Ok(ref generation) = result {
        write_generation_metrics(profile, generation);
    }
    #[cfg(windows)]
    if let Err(ref error) = result {
        local_acceptance_phase(&format!("decode_failed_{error:?}"));
    }
    let state = match result {
        Err(_) => TerminalState::Failed,
        Ok(generation)
            if generation.reason == Finish::Cancelled
                || admitted.cancelled.load(Ordering::Acquire) =>
        {
            TerminalState::Cancelled
        }
        Ok(_) => TerminalState::Completed,
    };
    write_drmf_terminal(control, generation_id, sequence, state)
}

#[allow(dead_code)]
fn accept_drmf_cancel(
    admitted: &GenerationControl,
    command: drm_llm::protocol::Control,
) -> Result<(), drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::{Control, ProtocolError};
    match command {
        Control::Cancel { generation_id } => admitted.cancel(generation_id)
            .map_err(|_| ProtocolError::InvalidIdentity),
        _ => Err(ProtocolError::InvalidControl),
    }
}

// Windows Product First acceptance-only phase markers use a separate file.
 // Never write diagnostics to binary DRMF stdout/stderr, or log prompts.
#[cfg(windows)]
fn local_acceptance_phase(stage: &str) {
    use std::io::Write as _;
    if let Some(path) = std::env::var_os("DRM_LOCAL_ACCEPT_REPORT") {
        if let Ok(mut report) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(report, "worker.stage={stage}");
        }
    }
}

// The launcher owns the reader lifetime and must close its endpoint on shutdown.
#[allow(dead_code)]
fn receive_drmf_cancellation(
    admitted: &GenerationControl,
    reader: &mut impl std::io::Read,
    closing: &AtomicBool,
) -> Result<(), drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::{read_frame, Channel, Frame, ProtocolError};
    let result = (|| {
        loop {
            match read_frame(reader, Channel::Control)? {
                Some(Frame::Control(command)) => accept_drmf_cancel(admitted, command)?,
                Some(_) => return Err(ProtocolError::WrongChannel),
                None => return Ok(()),
            }
        }
    })();
    // Loss of the control connection must not leave an orphaned generation.
    admitted.cancelled.store(true, Ordering::Release);
    // Windows may surface a local read shutdown as WSAESHUTDOWN or
    // WSAECONNABORTED rather than EOF. Suppress only the local teardown I/O
    // error; malformed frames and unexpected connection loss stay fail-closed.
    if closing.load(Ordering::Acquire) && result == Err(ProtocolError::Io) {
        return Ok(());
    }
    result
}

// Worker-side handshake only. The caller must supply a preverified build ID,
// model and isolated process. A self-reported HelloAck is NOT executable trust.
#[allow(dead_code)]
fn negotiate_admitted_worker(
    admitted: &GenerationControl,
    reader: &mut impl std::io::Read,
    control: &mut impl std::io::Write,
    build_id: &str,
) -> Result<(), drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::{
        read_frame, write_frame, Capability, Channel, Control, Frame, ProtocolError, VERSION,
    };
    let result = (|| {
        if admitted.cancelled.load(Ordering::Acquire) {
            return Err(ProtocolError::Negotiation);
        }
        if build_id.is_empty()
            || build_id.len() > 128
            || build_id.chars().any(char::is_control)
        {
            return Err(ProtocolError::InvalidIdentity);
        }
        match read_frame(reader, Channel::Control)? {
            Some(Frame::Control(Control::Hello {
                min_version,
                max_version,
            })) if min_version <= VERSION && VERSION <= max_version => {}
            Some(Frame::Control(Control::Hello { .. })) => {
                return Err(ProtocolError::Negotiation);
            }
            Some(Frame::Control(_)) => return Err(ProtocolError::InvalidControl),
            Some(_) => return Err(ProtocolError::WrongChannel),
            None => return Err(ProtocolError::Io),
        }
        if admitted.cancelled.load(Ordering::Acquire) {
            return Err(ProtocolError::Negotiation);
        }
        write_frame(
            control,
            Channel::Control,
            &Frame::Control(Control::HelloAck {
                version: VERSION,
                build_id: build_id.to_owned(),
                capabilities: vec![Capability::Generate, Capability::Cancel],
            }),
        )?;
        control.flush().map_err(|_| ProtocolError::Io)
    })();
    if result.is_err() {
        admitted.cancelled.store(true, Ordering::Release);
    }
    result
}

// Reject an untrusted, missing, or cancelled initial Generate before entering
// the decoder. A failed initial control read revokes the native generation.
#[allow(dead_code)]
fn read_admitted_generation(
    admitted: &GenerationControl,
    reader: &mut impl std::io::Read,
) -> Result<drm_llm::protocol::Control, drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::{read_frame, Channel, Control, Frame, ProtocolError};
    if admitted.cancelled.load(Ordering::Acquire) {
        return Err(ProtocolError::Negotiation);
    }
    let result = match read_frame(reader, Channel::Control) {
        Ok(Some(Frame::Control(command))) => match &command {
            Control::Generate { generation_id, .. } if *generation_id == admitted.id => {
                Ok(command)
            }
            Control::Generate { .. } => Err(ProtocolError::InvalidIdentity),
            _ => Err(ProtocolError::InvalidControl),
        },
        Ok(Some(_)) => Err(ProtocolError::WrongChannel),
        Ok(None) => Err(ProtocolError::Io),
        Err(error) => Err(error),
    };
    if result.is_err() {
        admitted.cancelled.store(true, Ordering::Release);
    }
    result
}

// The protected launcher supplies a pre-admitted model and a control endpoint
// whose close operation interrupts a blocked read. Never detach the reader.
#[allow(dead_code)]
fn run_admitted_worker<R: std::io::Read + Send>(
    engine: &NativeBackend,
    model: &LlamaModel,
    profile: Profile,
    admitted: &GenerationControl,
    mut reader: R,
    build_id: &str,
    close_reader: impl FnOnce(),
    text: &mut impl std::io::Write,
    control: &mut impl std::io::Write,
) -> Result<(), drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::ProtocolError;
    // The control endpoint is closed even if initial frame validation fails.
    let guard = CloseOnDrop(Some(close_reader));
    negotiate_admitted_worker(admitted, &mut reader, control, build_id)?;
    #[cfg(windows)]
    local_acceptance_phase("hello_ack");
    let command = read_admitted_generation(admitted, &mut reader)?;
    #[cfg(windows)]
    local_acceptance_phase("generate_received");
    let closing = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let closing_ref = &closing;
        let receiver =
            scope.spawn(move || receive_drmf_cancellation(admitted, &mut reader, closing_ref));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_drmf_generation(engine, model, profile, admitted, command, text, control)
        }));
        closing.store(true, Ordering::Release);
        drop(guard);
        let received = receiver.join().map_err(|_| ProtocolError::Io);
        match result {
            Ok(result) => result.and(received?),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

// Only a connected endpoint supplied by the trusted launcher is accepted.
// No listener or address is exposed by this adapter.
#[allow(dead_code)]
fn run_socket_worker(
    engine: &NativeBackend,
    model: &LlamaModel,
    profile: Profile,
    admitted: &GenerationControl,
    reader: std::net::TcpStream,
    build_id: &str,
    text: &mut impl std::io::Write,
    control: &mut impl std::io::Write,
) -> Result<(), drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::ProtocolError;
    if !reader.peer_addr().map_err(|_| ProtocolError::Io)?.ip().is_loopback() {
        return Err(ProtocolError::InvalidIdentity);
    }
    let shutdown = reader.try_clone().map_err(|_| ProtocolError::Io)?;
    run_admitted_worker(engine, model, profile, admitted, reader, build_id, move || {
        let _ = shutdown.shutdown(std::net::Shutdown::Read);
    }, text, control)
}

/// Entry point for a protected launcher that already verified the executable,
/// admitted the model and established dedicated IPC endpoints.
/// This does not establish OS isolation or verify artifact provenance.
pub fn serve_admitted_cpu<R: std::io::Read + Send>(
    engine: &NativeBackend,
    model: &LlamaModel,
    profile: Profile,
    generation_id: u64,
    reader: R,
    build_id: &str,
    close_reader: impl FnOnce(),
    text: &mut impl std::io::Write,
    control: &mut impl std::io::Write,
) -> Result<(), drm_llm::protocol::ProtocolError> {
    use drm_llm::protocol::ProtocolError;
    if !matches!(profile.placement, Placement::Cpu) {
        close_reader();
        return Err(ProtocolError::Negotiation);
    }
    let admitted = match GenerationControl::new(generation_id) {
        Ok(admitted) => admitted,
        Err(_) => {
            close_reader();
            return Err(ProtocolError::InvalidIdentity);
        }
    };
    run_admitted_worker(
        engine, model, profile, &admitted, reader, build_id, close_reader, text, control,
    )
}

/// Load a staged GGUF only *inside* the protected native worker process.
/// The trusted host must independently pin and verify the model, executable,
/// dependent DLLs, AppContainer token, Job and ACL rollback before invocation.
/// A valid GGUF header, a staged path or a successful decode is NOT a launch permit.
#[cfg(windows)]
pub fn serve_protected_staged_cpu<R: std::io::Read + Send>(
    reader: R,
    close_reader: impl FnOnce(),
    text: &mut impl std::io::Write,
    control: &mut impl std::io::Write,
) -> Result<(), String> {
    serve_staged_worker(reader, close_reader, text, control, false)
}

/// Local user-process worker; not a protected launch or isolation claim.
#[cfg(windows)]
pub fn serve_local_staged<R: std::io::Read + Send>(
    reader: R,
    close_reader: impl FnOnce(),
    text: &mut impl std::io::Write,
    control: &mut impl std::io::Write,
) -> Result<(), String> {
    serve_staged_worker(reader, close_reader, text, control, true)
}

#[cfg(windows)]
fn serve_staged_worker<R: std::io::Read + Send>(
    reader: R,
    close_reader: impl FnOnce(),
    text: &mut impl std::io::Write,
    control: &mut impl std::io::Write,
    local: bool,
) -> Result<(), String> {
    use std::fs;

    // The launcher stages a read-only model beside an isolated writable
    // working directory. Protected workers accept no model path from the
    // environment; local workers may use the host-selected absolute GGUF.
    let mut close_guard = CloseOnDrop(Some(close_reader));
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if cwd.file_name().and_then(|part| part.to_str()) != Some("rw")
        || std::env::var_os("DRM_HOST_ONLY_CANARY").is_some()
    {
        return Err("untrusted native worker layout".into());
    }
    let root = cwd.parent().ok_or("missing staged model root")?;
    let direct = if local { std::env::var_os("DRM_LOCAL_MODEL_PATH") } else { None };
    let model_path = match direct {
        Some(path) => {
            let path = std::path::PathBuf::from(path);
            if !path.is_absolute() || !path.file_name().and_then(|v| v.to_str())
                .is_some_and(drm_llm::local_wire::is_resident_model_file_name) {
                return Err("invalid local model path".into());
            }
            path
        }
        None => root.join("ro").join("model.gguf"),
    };
    let metadata = fs::symlink_metadata(&model_path).map_err(|e| e.to_string())?;
    if !metadata.file_type().is_file()
        || metadata.len() < drm_llm::gguf::HEADER_BYTES as u64
        || metadata.len() > 32 * 1024 * 1024 * 1024
    {
        return Err("invalid staged model".into());
    }

    // Only bounded, host-selected settings are admitted. The local user-process
    // worker may read the host-selected GGUF; protected workers ignore that path.
    // CPU is the backward-compatible default for isolated CI fixtures.
    local_acceptance_phase("staging_verified");
    let mut engine =
        NativeBackend::initialize().map_err(|e| format!("backend: {e:?}"))?;
    local_acceptance_phase("backend_ready");
    let profile = if local {
        local_worker_profile(&engine).map_err(|error| {
            local_acceptance_phase("profile_failed");
            error
        })?
    } else {
        Profile { placement: Placement::Cpu, context: 2048, batch: 128,
            threads: 4, output_tokens: 128 }
    };
    match profile.placement {
        Placement::Cpu => local_acceptance_phase("placement_cpu"),
        Placement::Vulkan { .. } => local_acceptance_phase("placement_vulkan"),
    }
    // stderr is the binary DRMF Control channel, not a logging sink.
    engine.backend.void_logs();
    let params = engine
        .model_params(profile)
        .map_err(|e| {
            local_acceptance_phase("model_params_failed");
            format!("profile: {e:?}")
        })?
        .with_use_mmap(false)
        .with_use_mlock(false);
    local_acceptance_phase("model_load_started");
    let model = LlamaModel::load_from_file(&engine.backend, &model_path, &params)
        .map_err(|e| {
            local_acceptance_phase("model_load_failed");
            format!("staged GGUF load: {e:?}")
        })?;
    local_acceptance_phase("model_loaded");
    // The CPU-only protected entry point must not reject a valid local Vulkan
    // profile after the GPU model has already been loaded.
    let admitted = GenerationControl::new(1).map_err(|e| format!("admission: {e:?}"))?;
    run_admitted_worker(
        &engine,
        &model,
        profile,
        &admitted,
        reader,
        "drm-protected-stdio-v1",
        close_guard.0.take().expect("reader close callback"),
        text,
        control,
    )
    .map_err(|e| format!("DRMF: {e:?}"))
}

fn local_worker_setting(name: &str, default: u32, min: u32, max: u32) -> Result<u32, String> {
    match std::env::var(name) {
        Ok(value) => {
            let number = value.parse::<u32>().map_err(|_| format!("invalid {name}"))?;
            if !(min..=max).contains(&number) {
                return Err(format!("invalid {name}"));
            }
            Ok(number)
        }
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(_) => Err(format!("invalid {name}")),
    }
}

fn local_worker_profile(engine: &NativeBackend) -> Result<Profile, String> {
    let backend = std::env::var("DRM_LOCAL_BACKEND").unwrap_or_else(|_| "cpu".into());
    let context = local_worker_setting("DRM_LOCAL_CONTEXT", 2048, 1024, 32768)?;
    let output_tokens = local_worker_setting("DRM_LOCAL_OUTPUT_TOKENS", 128, 1, 16384)?;
    let threads = local_worker_setting("DRM_LOCAL_THREADS", 4, 1, 256)?;
    let layers = local_worker_setting("DRM_LOCAL_GPU_LAYERS", 1024, 1, 1024)?;
    let placement = match backend.as_str() {
        "cpu" => Placement::Cpu,
        "auto" | "vulkan" => {
            let device = if cfg!(feature = "vulkan") && engine.gpu_offload_available() {
                list_llama_ggml_backend_devices().into_iter().filter(|device| {
                    device.backend.eq_ignore_ascii_case("vulkan")
                        && matches!(
                            device.device_type,
                            LlamaBackendDeviceType::Gpu | LlamaBackendDeviceType::IntegratedGpu
                        )
                }).max_by_key(|device| device.memory_free)
            } else {
                None
            };
            match device {
                Some(device) => Placement::Vulkan {
                    device_index: device.index,
                    layers,
                },
                None if backend == "auto" => Placement::Cpu,
                None => return Err("Vulkan GPU backend unavailable; select CPU".into()),
            }
        }
        _ => return Err("invalid DRM_LOCAL_BACKEND".into()),
    };
    Profile {
        placement,
        context,
        batch: 128,
        threads,
        output_tokens,
    }
    .validate()
    .map_err(|error| format!("invalid local profile: {error:?}"))
}

struct CloseOnDrop<F: FnOnce()>(Option<F>);

impl<F: FnOnce()> Drop for CloseOnDrop<F> {
    fn drop(&mut self) {
        if let Some(close) = self.0.take() {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(close)).is_err() {
                std::process::abort();
            }
        }
    }
}

#[cfg(test)]
mod generation_control_tests {
    use super::*;

    /// A Windows pipe may deliver a Cancel frame one byte at a time.
    /// Complete framing must cancel; a truncated frame must fail closed.
    #[test]
    fn fragmented_cancel_frame_is_bounded_and_fails_closed_on_truncation() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError};
        use std::io::{self, Read};

        struct OneByteReader<'a>(&'a [u8]);
        impl Read for OneByteReader<'_> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if buf.is_empty() || self.0.is_empty() { return Ok(0); }
                buf[0] = self.0[0];
                self.0 = &self.0[1..];
                Ok(1)
            }
        }

        let mut frame = Vec::new();
        write_frame(
            &mut frame, Channel::Control,
            &Frame::Control(Control::Cancel { generation_id: 7 }),
        ).unwrap();

        for truncated in [false, true] {
            let admitted = GenerationControl::new(7).unwrap();
            let input = if truncated { &frame[..frame.len() - 1] } else { frame.as_slice() };
            let result = receive_drmf_cancellation(
                &admitted, &mut OneByteReader(input), &AtomicBool::new(false),
            );
            assert_eq!(result, if truncated { Err(ProtocolError::Truncated) } else { Ok(()) });
            assert!(admitted.cancelled.load(Ordering::Acquire));
        }
    }

    #[test]
    fn socket_shutdown_unblocks_framed_control_reader() {
        use std::net::{TcpListener, TcpStream, Shutdown};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let _peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut reader, _) = listener.accept().unwrap();
        reader.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        let shutdown = reader.try_clone().unwrap();
        let admitted = GenerationControl::new(7).unwrap();
        let closing = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let admitted_ref = &admitted;
            let closing_ref = &closing;
            let handle = scope.spawn(move || {
                tx.send(()).unwrap();
                receive_drmf_cancellation(admitted_ref, &mut reader, closing_ref)
            });
            rx.recv_timeout(std::time::Duration::from_secs(1)).unwrap();
            closing.store(true, Ordering::Release);
            shutdown.shutdown(Shutdown::Read).unwrap();
            assert_eq!(handle.join().unwrap(), Ok(()));
        });
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn panic_closes_control_before_scoped_join() {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let result = std::panic::catch_unwind(|| {
            std::thread::scope(|scope| {
                let reader = scope.spawn(move || rx.recv_timeout(std::time::Duration::from_secs(2)));
                let guard = CloseOnDrop(Some(move || { let _ = tx.send(()); }));
                let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| panic!("decoder panic")));
                drop(guard);
                assert_eq!(reader.join().unwrap(), Ok(()));
                std::panic::resume_unwind(panic.unwrap_err());
            });
        });
        assert!(result.is_err());
    }


    #[test]
    fn cancellation_reader_accepts_framed_cancel_and_fails_closed() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError};
        let admitted = GenerationControl::new(7).unwrap();
        let mut bytes = Vec::new();
        write_frame(&mut bytes, Channel::Control, &Frame::Control(Control::Cancel { generation_id: 7 })).unwrap();
        receive_drmf_cancellation(&admitted, &mut bytes.as_slice(), &AtomicBool::new(false)).unwrap();
        assert!(admitted.cancelled.load(Ordering::Acquire));

        let admitted = GenerationControl::new(7).unwrap();
        let mut bytes = Vec::new();
        write_frame(&mut bytes, Channel::Control, &Frame::Control(Control::Cancel { generation_id: 8 })).unwrap();
        assert_eq!(receive_drmf_cancellation(&admitted, &mut bytes.as_slice(), &AtomicBool::new(false)), Err(ProtocolError::InvalidIdentity));
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn worker_hello_ack_precedes_generate_on_control_stream() {
        use drm_llm::protocol::{
            read_frame, write_frame, Capability, Channel, Control, Frame, VERSION,
        };
        let admitted = GenerationControl::new(7).unwrap();
        let mut requests = Vec::new();
        write_frame(
            &mut requests,
            Channel::Control,
            &Frame::Control(Control::Hello {
                min_version: VERSION,
                max_version: VERSION,
            }),
        )
        .unwrap();
        write_frame(
            &mut requests,
            Channel::Control,
            &Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: "prompt".into(),
                max_new_tokens: 4,
            }),
        )
        .unwrap();
        let mut input = requests.as_slice();
        let mut replies = Vec::new();
        negotiate_admitted_worker(&admitted, &mut input, &mut replies, "trusted").unwrap();
        assert_eq!(
            read_frame(&mut replies.as_slice(), Channel::Control),
            Ok(Some(Frame::Control(Control::HelloAck {
                version: VERSION,
                build_id: "trusted".into(),
                capabilities: vec![Capability::Generate, Capability::Cancel],
            })))
        );
        assert_eq!(
            read_admitted_generation(&admitted, &mut input),
            Ok(Control::Generate {
                generation_id: 7,
                prompt: "prompt".into(),
                max_new_tokens: 4,
            })
        );
        assert!(!admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn native_handshake_interoperates_with_host_generation_gate() {
        use drm_llm::protocol::{
            read_frame, write_frame, Channel, Control, Frame, GenerationGate, ProtocolError,
        };
        let mut host_gate =
            GenerationGate::new("trusted".into(), "prompt".into(), 7).unwrap();
        let admitted = GenerationControl::new(7).unwrap();
        let mut host_to_worker = Vec::new();
        write_frame(
            &mut host_to_worker,
            Channel::Control,
            &Frame::Control(host_gate.hello()),
        )
        .unwrap();
        let mut initial = host_to_worker.as_slice();
        let mut worker_to_host = Vec::new();
        negotiate_admitted_worker(&admitted, &mut initial, &mut worker_to_host, "trusted")
            .unwrap();
        let Frame::Control(ack) =
            read_frame(&mut worker_to_host.as_slice(), Channel::Control).unwrap().unwrap()
        else {
            panic!("expected framed HelloAck");
        };
        host_gate.accept_ack(&ack).unwrap();
        assert!(host_gate.is_negotiated());
        let generate = host_gate.generate("prompt", 4).unwrap();
        assert!(host_gate.is_dispatched());
        let mut command_bytes = Vec::new();
        write_frame(
            &mut command_bytes,
            Channel::Control,
            &Frame::Control(generate.clone()),
        )
        .unwrap();
        assert_eq!(
            read_admitted_generation(&admitted, &mut command_bytes.as_slice()),
            Ok(generate)
        );
        assert_eq!(
            host_gate.generate("prompt", 4),
            Err(ProtocolError::Negotiation)
        );
        assert!(!admitted.cancelled.load(Ordering::Acquire));

        let mut wrong_host_gate =
            GenerationGate::new("different-build".into(), "prompt".into(), 7).unwrap();
        assert_eq!(
            wrong_host_gate.accept_ack(&ack),
            Err(ProtocolError::Negotiation)
        );
    }

    #[test]
    fn worker_hello_rejects_generate_first_and_incompatible_version() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError, VERSION};
        let admitted = GenerationControl::new(7).unwrap();
        let mut requests = Vec::new();
        write_frame(
            &mut requests,
            Channel::Control,
            &Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: "prompt".into(),
                max_new_tokens: 4,
            }),
        )
        .unwrap();
        let mut replies = Vec::new();
        assert_eq!(
            negotiate_admitted_worker(&admitted, &mut requests.as_slice(), &mut replies, "trusted"),
            Err(ProtocolError::InvalidControl)
        );
        assert!(replies.is_empty());
        assert!(admitted.cancelled.load(Ordering::Acquire));

        let admitted = GenerationControl::new(7).unwrap();
        requests.clear();
        write_frame(
            &mut requests,
            Channel::Control,
            &Frame::Control(Control::Hello {
                min_version: VERSION - 1,
                max_version: VERSION - 1,
            }),
        )
        .unwrap();
        assert_eq!(
            negotiate_admitted_worker(&admitted, &mut requests.as_slice(), &mut replies, "trusted"),
            Err(ProtocolError::Negotiation)
        );
        assert!(replies.is_empty());
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn worker_hello_eof_invalid_build_and_ack_flush_fail_closed() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError, VERSION};
        let admitted = GenerationControl::new(7).unwrap();
        let mut replies = Vec::new();
        assert_eq!(
            negotiate_admitted_worker(&admitted, &mut std::io::empty(), &mut replies, "trusted"),
            Err(ProtocolError::Io)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));
        assert!(replies.is_empty());

        let mut hello = Vec::new();
        write_frame(
            &mut hello,
            Channel::Control,
            &Frame::Control(Control::Hello {
                min_version: VERSION,
                max_version: VERSION,
            }),
        )
        .unwrap();
        let admitted = GenerationControl::new(7).unwrap();
        assert_eq!(
            negotiate_admitted_worker(&admitted, &mut hello.as_slice(), &mut replies, ""),
            Err(ProtocolError::InvalidIdentity)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));

        struct RejectFlush;
        impl std::io::Write for RejectFlush {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                Ok(data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::Error::other("HelloAck not flushed"))
            }
        }
        let admitted = GenerationControl::new(7).unwrap();
        assert_eq!(
            negotiate_admitted_worker(
                &admitted,
                &mut hello.as_slice(),
                &mut RejectFlush,
                "trusted",
            ),
            Err(ProtocolError::Io)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn initial_control_eof_and_truncation_revoke_native_generation() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError};
        let admitted = GenerationControl::new(7).unwrap();
        assert_eq!(
            read_admitted_generation(&admitted, &mut std::io::empty()),
            Err(ProtocolError::Io)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));

        let admitted = GenerationControl::new(7).unwrap();
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            Channel::Control,
            &Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: "prompt".into(),
                max_new_tokens: 4,
            }),
        )
        .unwrap();
        bytes.pop();
        assert_eq!(
            read_admitted_generation(&admitted, &mut bytes.as_slice()),
            Err(ProtocolError::Truncated)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn unexpected_initial_control_type_is_rejected_and_cancels_admission() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError};
        let admitted = GenerationControl::new(7).unwrap();
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            Channel::Control,
            &Frame::Control(Control::Cancel { generation_id: 7 }),
        )
        .unwrap();
        assert_eq!(
            read_admitted_generation(&admitted, &mut bytes.as_slice()),
            Err(ProtocolError::InvalidControl)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn terminal_write_failure_never_commits_completion() {
        use drm_llm::protocol::{ProtocolError, TerminalState};
        struct BrokenWriter;
        impl std::io::Write for BrokenWriter {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("terminal control channel closed"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        assert_eq!(
            write_drmf_terminal(&mut BrokenWriter, 7, 0, TerminalState::Failed),
            Err(ProtocolError::Io)
        );
    }

    #[test]
    fn initial_generate_is_bound_to_admission_and_fenced_by_cancel() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError};
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            Channel::Control,
            &Frame::Control(Control::Generate {
                generation_id: 8,
                prompt: "prompt".into(),
                max_new_tokens: 4,
            }),
        )
        .unwrap();
        let admitted = GenerationControl::new(7).unwrap();
        assert_eq!(
            read_admitted_generation(&admitted, &mut bytes.as_slice()),
            Err(ProtocolError::InvalidIdentity)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));

        let admitted = GenerationControl::new(8).unwrap();
        admitted.cancel(8).unwrap();
        assert_eq!(
            read_admitted_generation(&admitted, &mut bytes.as_slice()),
            Err(ProtocolError::Negotiation)
        );

        let admitted = GenerationControl::new(8).unwrap();
        assert_eq!(
            read_admitted_generation(&admitted, &mut bytes.as_slice()),
            Ok(Control::Generate {
                generation_id: 8,
                prompt: "prompt".into(),
                max_new_tokens: 4,
            })
        );
        assert!(!admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn terminal_contains_last_text_watermark_and_flush_is_required() {
        use drm_llm::protocol::{read_frame, Channel, Control, Frame, ProtocolError, TerminalState};
        let mut bytes = Vec::new();
        write_drmf_terminal(&mut bytes, 7, 3, TerminalState::Cancelled).unwrap();
        let mut input = bytes.as_slice();
        assert_eq!(
            read_frame(&mut input, Channel::Control),
            Ok(Some(Frame::Control(Control::Terminal {
                generation_id: 7,
                through_sequence: 3,
                state: TerminalState::Cancelled,
            })))
        );
        assert_eq!(read_frame(&mut input, Channel::Control), Ok(None));

        struct RejectFlush;
        impl std::io::Write for RejectFlush {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                Ok(data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::Error::other("terminal flush failed"))
            }
        }
        assert_eq!(
            write_drmf_terminal(&mut RejectFlush, 7, 3, TerminalState::Completed),
            Err(ProtocolError::Io)
        );
    }

    #[test]
    fn local_shutdown_io_error_is_not_treated_as_remote_disconnect() {
        use drm_llm::protocol::ProtocolError;
        struct BrokenReader;
        impl std::io::Read for BrokenReader {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("local read shutdown"))
            }
        }
        let admitted = GenerationControl::new(7).unwrap();
        assert_eq!(
            receive_drmf_cancellation(&admitted, &mut BrokenReader, &AtomicBool::new(true)),
            Ok(())
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));

        let admitted = GenerationControl::new(7).unwrap();
        assert_eq!(
            receive_drmf_cancellation(&admitted, &mut BrokenReader, &AtomicBool::new(false)),
            Err(ProtocolError::Io)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn local_shutdown_does_not_mask_truncated_control_frame() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError};
        let admitted = GenerationControl::new(7).unwrap();
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            Channel::Control,
            &Frame::Control(Control::Cancel { generation_id: 7 }),
        )
        .unwrap();
        bytes.pop();
        assert_eq!(
            receive_drmf_cancellation(&admitted, &mut bytes.as_slice(), &AtomicBool::new(true)),
            Err(ProtocolError::Truncated)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn unexpected_control_io_error_revokes_generation_without_local_shutdown() {
        use drm_llm::protocol::ProtocolError;
        struct BrokenReader;
        impl std::io::Read for BrokenReader {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("remote control transport failed"))
            }
        }
        let admitted = GenerationControl::new(7).unwrap();
        let closing = AtomicBool::new(false);
        assert_eq!(
            receive_drmf_cancellation(&admitted, &mut BrokenReader, &closing),
            Err(ProtocolError::Io)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn local_shutdown_does_not_mask_invalid_control_identity() {
        use drm_llm::protocol::{write_frame, Channel, Control, Frame, ProtocolError};
        let admitted = GenerationControl::new(7).unwrap();
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            Channel::Control,
            &Frame::Control(Control::Cancel { generation_id: 8 }),
        )
        .unwrap();
        assert_eq!(
            receive_drmf_cancellation(&admitted, &mut bytes.as_slice(), &AtomicBool::new(true)),
            Err(ProtocolError::InvalidIdentity)
        );
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn cancellation_is_fenced_to_admitted_identity() {
        assert!(GenerationControl::new(0).is_err());
        let control = GenerationControl::new(7).unwrap();
        assert!(control.cancel(8).is_err());
        assert!(!control.cancelled.load(Ordering::Acquire));
        use drm_llm::protocol::{Control, ProtocolError};
        assert_eq!(accept_drmf_cancel(&control, Control::Cancel { generation_id: 8 }), Err(ProtocolError::InvalidIdentity));
        assert_eq!(accept_drmf_cancel(&control, Control::Shutdown), Err(ProtocolError::InvalidControl));
        accept_drmf_cancel(&control, Control::Cancel { generation_id: 7 }).unwrap();
        accept_drmf_cancel(&control, Control::Cancel { generation_id: 7 }).unwrap();
        assert!(control.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn worker_handshake_rejects_precancelled_and_wrong_channel_before_ack() {
        use drm_llm::protocol::{write_frame, Channel, Frame, ProtocolError};
        let admitted = GenerationControl::new(7).unwrap();
        admitted.cancel(7).unwrap();
        let mut replies = Vec::new();
        assert_eq!(
            negotiate_admitted_worker(
                &admitted,
                &mut std::io::empty(),
                &mut replies,
                "trusted",
            ),
            Err(ProtocolError::Negotiation)
        );
        assert!(replies.is_empty());

        let admitted = GenerationControl::new(7).unwrap();
        let mut text = Vec::new();
        write_frame(
            &mut text,
            Channel::Text,
            &Frame::Text {
                generation_id: 7,
                sequence: 1,
                text: "not hello".into(),
            },
        )
        .unwrap();
        assert_eq!(
            negotiate_admitted_worker(&admitted, &mut text.as_slice(), &mut replies, "trusted"),
            Err(ProtocolError::WrongChannel)
        );
        assert!(replies.is_empty());
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn worker_handshake_validates_build_id_and_compatible_version_ranges() {
        use drm_llm::protocol::{
            read_frame, write_frame, Channel, Control, Frame, ProtocolError, VERSION,
        };
        let hello = |min_version, max_version| {
            let mut bytes = Vec::new();
            write_frame(
                &mut bytes,
                Channel::Control,
                &Frame::Control(Control::Hello {
                    min_version,
                    max_version,
                }),
            )
            .unwrap();
            bytes
        };
        for build_id in ["".to_string(), "x".repeat(129), "bad\nbuild".to_string()] {
            let admitted = GenerationControl::new(7).unwrap();
            let mut replies = Vec::new();
            assert_eq!(
                negotiate_admitted_worker(
                    &admitted,
                    &mut hello(VERSION, VERSION).as_slice(),
                    &mut replies,
                    &build_id,
                ),
                Err(ProtocolError::InvalidIdentity)
            );
            assert!(replies.is_empty());
            assert!(admitted.cancelled.load(Ordering::Acquire));
        }

        for (min_version, max_version) in [
            (VERSION - 1, VERSION),
            (VERSION, VERSION + 1),
        ] {
            let admitted = GenerationControl::new(7).unwrap();
            let mut replies = Vec::new();
            negotiate_admitted_worker(
                &admitted,
                &mut hello(min_version, max_version).as_slice(),
                &mut replies,
                "trusted",
            )
            .unwrap();
            assert!(read_frame(&mut replies.as_slice(), Channel::Control)
                .unwrap()
                .is_some());
            assert!(!admitted.cancelled.load(Ordering::Acquire));
        }

        let admitted = GenerationControl::new(7).unwrap();
        let mut replies = Vec::new();
        assert_eq!(
            negotiate_admitted_worker(
                &admitted,
                &mut hello(VERSION + 1, VERSION + 1).as_slice(),
                &mut replies,
                "trusted",
            ),
            Err(ProtocolError::Negotiation)
        );
        assert!(replies.is_empty());
        assert!(admitted.cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn generate_wire_bounds_reject_invalid_fields_without_output() {
        use drm_llm::protocol::{
            read_frame, write_frame, Channel, Control, Frame, ProtocolError,
        };
        for frame in [
            Frame::Control(Control::Generate {
                generation_id: 0,
                prompt: "prompt".into(),
                max_new_tokens: 4,
            }),
            Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: String::new(),
                max_new_tokens: 4,
            }),
            Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: "prompt".into(),
                max_new_tokens: 0,
            }),
            Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: "prompt".into(),
                max_new_tokens: 32769,
            }),
            Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: "x".repeat(128 * 1024 + 1),
                max_new_tokens: 4,
            }),
        ] {
            let mut bytes = Vec::new();
            assert_eq!(
                write_frame(&mut bytes, Channel::Control, &frame),
                Err(ProtocolError::InvalidControl)
            );
            assert!(bytes.is_empty());
        }

        let boundary = Frame::Control(Control::Generate {
            generation_id: 7,
            prompt: "x".repeat(128 * 1024),
            max_new_tokens: 32768,
        });
        let mut bytes = Vec::new();
        write_frame(&mut bytes, Channel::Control, &boundary).unwrap();
        assert_eq!(
            read_frame(&mut bytes.as_slice(), Channel::Control),
            Ok(Some(boundary))
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_settings_reject_invalid_gpu_layer_bounds() {
        let baseline = Profile {
            placement: Placement::Cpu,
            context: 4096,
            batch: 128,
            threads: 8,
            output_tokens: 512,
        };
        assert!(baseline.validate().is_ok());
        assert_eq!(
            Profile {
                placement: Placement::Vulkan { device_index: 0, layers: 0 },
                ..baseline
            }.validate().unwrap_err(),
            EngineError::Profile
        );
        assert_eq!(
            Profile {
                placement: Placement::Vulkan { device_index: 0, layers: 1025 },
                ..baseline
            }.validate().unwrap_err(),
            EngineError::Profile
        );
    }

    #[test]
    fn profile_validation_enforces_numeric_boundaries() {
        let minimum = Profile {
            placement: Placement::Cpu,
            context: 128,
            batch: 1,
            threads: 1,
            output_tokens: 1,
        };
        assert!(minimum.validate().is_ok());
        let maximum = Profile {
            placement: Placement::Cpu,
            context: 32768,
            batch: 512,
            threads: 256,
            output_tokens: 16384,
        };
        assert!(maximum.validate().is_ok());

        let baseline = profile();
        for candidate in [
            Profile { context: 127, ..baseline },
            Profile { context: 32769, ..baseline },
            Profile { batch: 0, ..baseline },
            Profile { batch: 513, ..baseline },
            Profile { context: 256, batch: 257, ..baseline },
            Profile { threads: 0, ..baseline },
            Profile { threads: 257, ..baseline },
            Profile { output_tokens: 0, ..baseline },
            Profile { context: 32768, output_tokens: 16385, ..baseline },
            Profile { context: 128, batch: 1, threads: 1, output_tokens: 128, ..baseline },
        ] {
            assert_eq!(candidate.validate().unwrap_err(), EngineError::Profile);
        }
    }

    fn profile() -> Profile {
        Profile { placement: Placement::Cpu, context: 2048, batch: 256, threads: 8, output_tokens: 64 }
    }

    #[test]
    fn streaming_utf8_handles_every_byte_boundary() {
        let source = "Aé中🙂Z";
        let mut bytes = Vec::new();
        let mut emitted = 0;
        let mut received = String::new();
        for byte in source.bytes() {
            bytes.push(byte);
            emit_utf8_prefix(&bytes, &mut emitted, &mut |text| {
                received.push_str(text);
                Ok(())
            }).unwrap();
            assert!(source.starts_with(&received));
        }
        assert_eq!(received, source);
        assert_eq!(emitted, bytes.len());
    }

    #[test]
    fn streaming_utf8_rejects_invalid_and_propagates_sink_failure() {
        let mut emitted = 0;
        assert_eq!(
            emit_utf8_prefix(&[0xff], &mut emitted, &mut |_| Ok(())),
            Err(EngineError::InvalidUtf8)
        );
        assert_eq!(
            emit_utf8_prefix(b"ok", &mut emitted, &mut |_| Err(EngineError::Decode)),
            Err(EngineError::Decode)
        );
        assert_eq!(emitted, 0);
    }

    #[test]
    fn bounds_reject_excess_and_invalid_placement() {
        assert!(profile().validate().is_ok());
        for p in [
            Profile { context: 0, ..profile() },
            Profile { batch: 513, ..profile() },
            Profile { threads: 0, ..profile() },
            Profile { output_tokens: 2048, ..profile() },
            Profile { placement: Placement::Vulkan { device_index: 0, layers: 0 }, ..profile() },
        ] { assert_eq!(p.validate().unwrap_err(), EngineError::Profile); }
    }

    #[test]
    #[cfg(not(feature = "vulkan"))]
    fn native_cpu_backend_and_no_gpu_fallback() {
        let engine = NativeBackend::initialize().unwrap();
        assert!(engine.model_params(profile()).is_ok());
        assert!(matches!(engine.model_params(Profile {
            placement: Placement::Vulkan { device_index: 0, layers: 8 }, ..profile()
        }), Err(EngineError::DeviceUnavailable)));
        assert!(list_llama_ggml_backend_devices().iter()
            .any(|d| matches!(d.device_type, LlamaBackendDeviceType::Cpu)));
    }
}

// Fixed test-only entrypoint; no general-purpose model loading API.
// Fixed test-only entrypoint; no general-purpose model loading API.
#[cfg(feature = "reference-fixture")]
pub mod reference;

#[cfg(feature = "reference-fixture")]
mod request;

// Native admission remains internal until trusted worker launch is accepted.
mod admission;

#[cfg(test)]
mod native_control_contract_tests {
    use super::admission::{AdmissionError, NativeAdmission};
    use std::sync::atomic::Ordering;

    /// A HelloAck is a compatibility check, not permission to load an arbitrary model.
    #[test]
    fn generation_is_not_admitted_twice_after_cancel() {
        let permit = NativeAdmission::new(27).unwrap();
        assert_eq!(permit.admit(28).err(), Some(AdmissionError::Invalid));
        let cancellation = permit.admit(27).unwrap();
        assert!(!cancellation.load(Ordering::Acquire));
        permit.cancel(27).unwrap();
        assert!(cancellation.load(Ordering::Acquire));
        assert_eq!(permit.admit(27).err(), Some(AdmissionError::Cancelled));
    }
}

#[cfg(test)]
#[test]
fn close_callback_panic_aborts_subprocess() {
    use std::process::{Command, Stdio};
    const CHILD: &str = "DRM_CLOSE_PANIC_CHILD";
    if std::env::var_os(CHILD).is_some() {
        drop(CloseOnDrop(Some(|| panic!("close callback panic"))));
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["close_callback_panic_aborts_subprocess", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                assert_eq!(status.signal(), Some(6));
            }
            #[cfg(windows)]
            assert_eq!(status.code(), Some(0xC0000409u32 as i32));
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("close callback subprocess did not abort");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(feature = "local-worker")]
pub mod local_resident;
