//! Native engine candidate. No model file path or inference command is exposed.
//! This workspace must not be linked into the desktop or Core before launch trust
//! and native isolation acceptance. CI only initializes the pinned CPU backend.
#![forbid(unsafe_code)]
use llama_cpp_2::{
    context::params::LlamaContextParams,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{params::LlamaModelParams, LlamaModel},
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
            || !(1..=4096).contains(&self.output_tokens)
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

    /// Execute one admitted generation against an already trusted model.
    /// A native cancel flag remains owned by the admission state until decode ends.
    #[allow(dead_code)]
    fn decode_admitted(
        &self,
        model: &LlamaModel,
        profile: Profile,
        prompt: &str,
        generation_id: u64,
        admission: &admission::NativeAdmission,
    ) -> Result<Generation, EngineError> {
        let cancelled = admission.admit(generation_id)
            .map_err(|_| EngineError::Prompt)?;
        self.decode_candidate(model, profile, prompt, cancelled)
    }

    /// Type-checked decoder for an already admitted model. Deliberately private
    /// until a protected worker supplies the trusted model. No loading entrypoint.
    fn decode_candidate(
        &self,
        model: &LlamaModel,
        profile: Profile,
        prompt: &str,
        cancelled: &AtomicBool,
    ) -> Result<Generation, EngineError> {
        let p = profile.validate()?;
        if prompt.is_empty() || prompt.len() > 128 * 1024 {
            return Err(EngineError::Prompt);
        }
        let start = Instant::now();
        if cancelled.load(Ordering::Acquire) {
            return Ok(Generation::cancelled(start.elapsed()));
        }
        let tokens = model.vocab().tokenize(prompt.as_bytes(), true, false);
        if cancelled.load(Ordering::Acquire) {
            return Ok(Generation::cancelled(start.elapsed()));
        }
        if tokens.is_empty() || tokens.len().checked_add(p.output_tokens as usize)
            .is_none_or(|n| n > p.context as usize)
        {
            return Err(EngineError::Prompt);
        }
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
        let mut sampler = LlamaSampler::greedy();
        let mut bytes = Vec::new();
        let mut generated = 0u32;
        let mut reason = Finish::TokenLimit;
        let mut first_token = None;
        for _ in 0..p.output_tokens {
            if cancelled.load(Ordering::Acquire) {
                reason = Finish::Cancelled;
                break;
            }
            let token = sampler.sample(&ctx, batch.n_tokens() - 1);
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
            generated += 1;
            first_token.get_or_insert_with(|| start.elapsed());
            if generated == p.output_tokens {
                break;
            }
            batch.clear();
            batch.add(token, position, &[0], true).map_err(|_| EngineError::Decode)?;
            position += 1;
            ctx.decode(&mut batch).map_err(|_| EngineError::Decode)?;
        }
        // A terminal partial UTF-8 token is an explicit error, never replacement text.
        let text = String::from_utf8(bytes).map_err(|_| EngineError::InvalidUtf8)?;
        Ok(Generation { text, prompt_tokens: tokens.len(), generated_tokens: generated,
            prefill, first_token, elapsed: start.elapsed(), reason })
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    fn profile() -> Profile {
        Profile { placement: Placement::Cpu, context: 2048, batch: 256, threads: 8, output_tokens: 64 }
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
