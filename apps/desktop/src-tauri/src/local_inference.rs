//! Product First: actual CPU GGUF generation in a separate *local* process.
//! The user explicitly selects the GGUF. This is not a trusted AppContainer
//! launch, signed release or security gate PASS. Never execute arbitrary argv.
use drm_composition::{Core, CoreReply, CoreResult, LocalChat};
use drm_llm::local_wire::{assistant_context, ResponseMode, Turn, MAX_HISTORY, MAX_PROMPT_BYTES};
use crate::resident_worker::ResidentWorker;
use drm_contracts::{
    dto::{
        CancelGenerationParams, CancelGenerationResult, CancellationOutcome, Command,
        OperationRequest, PerformanceSnapshot,
    },
    GenerationState,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter};
#[cfg(test)]
use std::time::{Duration, Instant};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const WORKER: &str = "drm-stdio-local-worker.exe";
const CPU_WORKER: &str = "drm-worker-cpu.exe";


#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub name: String,
    pub size_bytes: String,
    pub sha256: String,
    pub architecture: Option<String>,
    pub context_length: Option<u64>,
    pub layers: Option<u64>,
    pub embedding_length: Option<u64>,
    pub attention_heads: Option<u64>,
    pub kv_heads: Option<u64>,
    pub key_length: Option<u64>,
    pub value_length: Option<u64>,
    pub file_type: Option<u64>,
    pub parameter_count: Option<u64>,
    pub vision_candidates: Vec<String>,
    pub mode: &'static str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedGeneration {
    pub generation_id: String,
    pub session_id: String,
    pub stream_epoch: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DeltaEvent {
    generation_id: String,
    session_id: String,
    stream_epoch: String,
    text: String,
    persisted_seq: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MetricsEvent {
    generation_id: String,
    session_id: String,
    stream_epoch: String,
    report: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminalEvent {
    generation_id: String,
    session_id: String,
    stream_epoch: String,
    state: String,
    error: Option<String>,
}

struct Job {
    id: StartedGeneration,
    cancelled: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

/// Settings belong to the desktop owner; only validated fields are forwarded
/// to the native worker. No user-controlled command-line flags are launched.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceSettings {
    pub backend: BackendMode,
    pub context: u32,
    pub max_new_tokens: u32,
    pub threads: u32,
    pub gpu_layers: u32,
    #[serde(default)]
    pub response_mode: ResponseMode,
    #[serde(default)]
    pub system_prompt: String,
    #[serde(default)]
    pub sampling: drm_llm::local_wire::SamplingParams,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackendMode {
    Cpu,
    Auto,
    Vulkan,
}

impl BackendMode {
    pub(super) fn worker_value(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Auto => "auto",
            Self::Vulkan => "vulkan",
        }
    }
}

impl Default for InferenceSettings {
    fn default() -> Self {
        Self {
            backend: BackendMode::Cpu,
            context: 2048,
            max_new_tokens: 128,
            threads: 4,
            gpu_layers: 1024,
            response_mode: ResponseMode::ModelDefault,
            system_prompt: String::new(),
            sampling: drm_llm::local_wire::SamplingParams::default(),
        }
    }
}

impl InferenceSettings {
    fn validated(self) -> Result<Self, String> {
        if !(1024..=32768).contains(&self.context)
            || !(1..=16384).contains(&self.max_new_tokens)
            || self.max_new_tokens >= self.context
            || !(1..=256).contains(&self.threads)
            || !(1..=1024).contains(&self.gpu_layers)
            || (!self.system_prompt.is_empty()
                && (self.system_prompt.len() > drm_llm::local_wire::MAX_SYSTEM_PROMPT_BYTES
                    || self.system_prompt.chars().any(char::is_control)))
            || !self.sampling.valid()
        {
            return Err("Invalid inference settings".into());
        }
        Ok(self)
    }
}

#[derive(Default)]
struct State {
    model: Option<PathBuf>,
    model_identity: Option<drm_llm::registry::ModelEvidence>,
    job: Option<Job>,
    settings: InferenceSettings,
    stopping: bool,
    updating: bool,
    performance: PerformanceSnapshot,
}

#[derive(Default)]
pub struct LocalInference {
    state: Mutex<State>,
    resident: Mutex<Option<ResidentWorker>>,
}

fn select_worker(exe: &Path, backend: BackendMode) -> Result<PathBuf, String> {
    if backend == BackendMode::Cpu {
        let cpu = exe.with_file_name(CPU_WORKER);
        if cpu.is_file() { return Ok(cpu); }
    }
    let worker = exe.with_file_name(WORKER);
    if !worker.is_file() { return Err("Requested runtime is missing from this installation".into()); }
    Ok(worker)
}

fn worker_binary(backend: BackendMode) -> Result<PathBuf, String> {
    if !cfg!(windows) { return Err("Local CPU worker is Windows-only".into()); }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    select_worker(&exe, backend)
}

// Conservative filename association; never claims runtime vision compatibility.
fn vision_family(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".gguf").unwrap_or(&lower);
    let stem = stem.strip_prefix("mmproj-").unwrap_or(stem);
    let parts: Vec<&str> = stem.split('-').collect();
    let end = parts.iter().position(|p| {
        let p = p.strip_prefix("ud-").unwrap_or(p);
        p.starts_with("iq") || p.starts_with("tq") ||
        (p.starts_with('q') && p.as_bytes().get(1).is_some_and(|c| c.is_ascii_digit())) ||
        matches!(p, "bf16" | "f16" | "f32" | "ud")
    }).unwrap_or(parts.len());
    parts[..end].join("-")
}

fn vision_family_matches(model: &str, projector: &str) -> bool {
    let m = vision_family(model);
    let p = vision_family(projector);
    !m.is_empty() && !p.is_empty() && (m == p || m.strip_prefix(&p).is_some_and(|s| s.starts_with('-')))
}

#[cfg(test)]
#[test]
fn vision_family_matching_is_conservative() {
    assert!(vision_family_matches("Qwen3.8-27B-Q4_K_M.gguf", "mmproj-Qwen3.8-27B-BF16.gguf"));
    assert!(vision_family_matches("Qwen3.8-Flash-Next-Gyro-S-TQ1_0.gguf", "mmproj-Qwen3.8-Flash-Next-BF16.gguf"));
    assert!(!vision_family_matches("Qwen3.6-35B-A3B-UD-IQ2_M.gguf", "mmproj-Qwen3.8-27B-BF16.gguf"));
}

pub(super) fn validate_model_kind(path: &Path) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    if name.starts_with("mmproj") {
        return Err("mmproj — вспомогательный модуль зрения, выберите основную языковую модель GGUF".into());
    }
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut reader = std::io::BufReader::new(file);
    match drm_llm::gguf::inspect_architecture(&mut reader) {
        Ok(Some(arch)) if drm_llm::gguf::is_projector_architecture(&arch) => Err(format!("GGUF {arch}: модуль зрения, не языковая модель")),
        Ok(_) => Ok(()),
        Err(error) => Err(format!("Некорректный заголовок или метаданные GGUF: {error:?}")),
    }
}

fn valid_model(path: &Path) -> Result<fs::Metadata, String> {
    let name = path.file_name().and_then(|x| x.to_str());
    if !path.is_absolute()
        || !name.is_some_and(drm_llm::local_wire::is_resident_model_file_name)
    {
        return Err("Select an absolute .gguf file path".into());
    }
    let info = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !info.file_type().is_file() || info.len() < 64 {
        return Err("GGUF must be a regular file of at least 64 bytes".into());
    }
    validate_model_kind(path)?;
    Ok(info)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control)
}

pub(super) fn fresh_id(label: &str) -> String {
    let n = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().as_nanos();
    format!("{label}-{nanos:x}-{:x}-{n:x}", std::process::id())
}

impl LocalInference {
    /// Hold admission closed while the explicitly requested update is prepared.
    pub fn begin_update(&self) -> Result<(), String> {
        let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
        if state.stopping || state.updating || state.job.is_some() {
            return Err("Завершите генерацию перед обновлением".into());
        }
        state.updating = true;
        Ok(())
    }

    pub fn end_update(&self) {
        if let Ok(mut state) = self.state.lock() { state.updating = false; }
    }

    /// Re-open admission if the process is still alive after a shutdown or
    /// update handoff that never completed. The resident runtime was already
    /// dropped by stop_all(), so clearing the flags is safe: the next start
    /// spawns a fresh worker.
    pub fn recover(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.stopping = false;
            state.updating = false;
        }
    }

    pub fn configure(&self, settings: InferenceSettings) -> Result<InferenceSettings, String> {
        let settings = settings.validated()?;
        let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
        if state.job.is_some() {
            return Err("Stop the active generation before changing settings".into());
        }
        if state.stopping || state.updating { return Err("runtime is shutting down or updating".into()); }
        // Worker restart is needed only when startup params (placement,
        // context, threads, output budget) change. Per-generation wire params
        // (response_mode, system_prompt, sampling) do not require a restart.
        let startup_changed = state.settings.backend != settings.backend
            || state.settings.context != settings.context
            || state.settings.max_new_tokens != settings.max_new_tokens
            || state.settings.threads != settings.threads
            || state.settings.gpu_layers != settings.gpu_layers;
        if startup_changed {
            self.resident.lock().map_err(|_| "resident runtime unavailable")?.take();
        }
        state.settings = settings.clone();
        Ok(settings)
    }

    pub fn available(&self) -> bool {
        self.state.lock().is_ok_and(|s| s.model.is_some() && worker_binary(s.settings.backend).is_ok())
    }

    pub fn select_model(&self, path: String) -> Result<ModelInfo, String> {
        let selected = PathBuf::from(path);
        valid_model(&selected)?;
        validate_model_kind(&selected)?;
        {
            let state = self.state.lock().map_err(|_| "runtime unavailable")?;
            worker_binary(state.settings.backend)?;
            if state.job.is_some() {
                return Err("Stop the active generation before changing models".into());
            }
            if state.stopping || state.updating { return Err("runtime is shutting down or updating".into()); }
        }
        let identity = {
            let mut file = File::open(&selected).map_err(|e| e.to_string())?;
            drm_llm::registry::inspect_file(&mut file, &AtomicBool::new(false))
                .map_err(|error| format!("Не удалось вычислить SHA-256 GGUF: {error:?}"))?
        };
        let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
        worker_binary(state.settings.backend)?;
        if state.job.is_some() {
            return Err("Stop the active generation before changing models".into());
        }
        let name = selected.file_name()
            .and_then(|v| v.to_str())
            .ok_or("Invalid model filename")?.to_owned();
        if state.stopping || state.updating { return Err("runtime is shutting down or updating".into()); }
        if state.model.as_ref() != Some(&selected) || state.model_identity.as_ref() != Some(&identity) {
            self.resident.lock().map_err(|_| "resident runtime unavailable")?.take();
        }
        state.model = Some(selected.clone());
        state.model_identity = Some(identity.clone());
        let name = fs::File::open(&selected).ok()
            .and_then(|file| drm_llm::gguf::inspect_name(&mut std::io::BufReader::new(file)).ok().flatten())
            .filter(|value| !value.trim().is_empty() && !value.chars().any(char::is_control))
            .unwrap_or(name);
        let architecture = fs::File::open(&selected).ok().and_then(|file| drm_llm::gguf::inspect_architecture(&mut std::io::BufReader::new(file)).ok().flatten());
        let vision_candidates = selected.parent().into_iter().flat_map(|dir| [Some(dir), dir.parent()]).flatten().filter_map(|dir| fs::read_dir(dir).ok()).flatten().take(512).filter_map(Result::ok).filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file())).filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.to_ascii_lowercase().ends_with(".gguf") || !vision_family_matches(&selected.file_name()?.to_string_lossy(), &name) { return None; }
            let file = fs::File::open(entry.path()).ok()?;
            let arch = drm_llm::gguf::inspect_architecture(&mut std::io::BufReader::new(file)).ok().flatten()?;
            drm_llm::gguf::is_projector_architecture(&arch).then(|| entry.path().to_string_lossy().into_owned())
        }).collect();
        let parameters = architecture.as_deref().and_then(|arch| {
            let file = fs::File::open(&selected).ok()?;
            Some(drm_llm::gguf::inspect_model_parameters(&mut std::io::BufReader::new(file), arch))
        }).unwrap_or_default();
        Ok(ModelInfo { context_length: parameters.context_length, layers: parameters.layers, embedding_length: parameters.embedding_length, attention_heads: parameters.attention_heads, kv_heads: parameters.kv_heads, key_length: parameters.key_length, value_length: parameters.value_length, file_type: parameters.file_type, parameter_count: parameters.parameter_count, name, size_bytes: identity.bytes.to_string(), sha256: identity.id, mode: "local-resident", architecture, vision_candidates })
    }

    pub fn cancel(
        &self, request: &OperationRequest,
    ) -> Result<Option<CancelGenerationResult>, String> {
        let Command::CancelGeneration(params) = &request.request else { return Ok(None); };
        let state = self.state.lock().map_err(|_| "runtime unavailable")?;
        let Some(job) = state.job.as_ref() else { return Ok(None); };
        if job.id.generation_id != params.generation_id
            || job.id.session_id != params.session_id
            || job.id.stream_epoch != params.stream_epoch
        {
            return Err("generation does not belong to the requested session and epoch".into());
        }
        job.cancelled.store(true, Ordering::Release);
        Ok(Some(CancelGenerationResult {
            generation_id: job.id.generation_id.clone(),
            outcome: CancellationOutcome::Requested,
        }))
    }

    pub fn start(
        self: &Arc<Self>,
        core: Arc<Mutex<Core>>,
        app: AppHandle,
        session_id: String,
        prompt: String,
    ) -> Result<StartedGeneration, String> {
        if !cfg!(windows) { return Err("Local CPU generation requires Windows".into()); }
        if !valid_id(&session_id) || prompt.trim().is_empty()
            || prompt.len() > 128 * 1024
        {
            return Err("Invalid session or prompt".into());
        }
        let id = StartedGeneration {
            generation_id: fresh_id("gen"),
            session_id,
            stream_epoch: fresh_id("epoch"),
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let (model, identity, settings, worker, performance) = {
            let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
            if state.stopping || state.updating { return Err("runtime is shutting down or updating".into()); }
            if state.job.is_some() { return Err("Another generation is active".into()); }
            let model = state.model.clone().ok_or("Select a GGUF first")?;
            let identity = state.model_identity.clone().ok_or("Выберите GGUF заново для регистрации SHA-256")?;
            valid_model(&model)?;
            validate_model_kind(&model)?;
            let worker = worker_binary(state.settings.backend)?;
            state.job = Some(Job { id: id.clone(), cancelled: Arc::clone(&cancelled), join: None });
            state.performance = PerformanceSnapshot {
                generation_id: Some(id.generation_id.clone()),
                session_id: Some(id.session_id.clone()),
                model_sha256: Some(identity.id.clone()),
                context_length: Some(state.settings.context),
                ..PerformanceSnapshot::default()
            };
            (model, identity, state.settings.clone(), worker, state.performance.clone())
        };
        let (chat, history) = match (|| -> Result<(LocalChat, Vec<Turn>), String> {
            let mut core = core.lock().map_err(|_| "core unavailable".to_owned())?;
            core.update_performance(performance);
            if !core.storage_active() {
                return Err("Create or select a local session first".into());
            }
            let history = conversation_history(&mut core, &id.session_id, &prompt)?;
            let chat = core.start_process_local_chat(
                id.generation_id.clone(), id.session_id.clone(),
                id.stream_epoch.clone(), prompt.clone(),
            ).map_err(|e| format!("{e:?}"))?;
            Ok((chat, history))
        })()
        {
            Ok(chat) => chat,
            Err(error) => {
                self.clear(&id.generation_id);
                return Err(error);
            }
        };
        let runtime = Arc::clone(self);
        let metrics_core = Arc::clone(&core);
        let id_for_thread = id.clone();
        let launch = thread::Builder::new().name("drm-local-worker".into()).spawn(move || {
            let mut chat = chat;
            let result = (|| {
                let mut file = File::open(&model).map_err(|e| e.to_string())?;
                let current = drm_llm::registry::inspect_file(&mut file, &cancelled)
                    .map_err(|error| format!("Повторная проверка SHA-256 не выполнена: {error:?}"))?;
                if current != identity {
                    return Err("GGUF изменился после регистрации SHA-256; выберите файл заново".into());
                }
                let metric_model_sha256 = identity.id.clone();
                let metric_context_length = settings.context;
                runtime.run_resident(
                    &model,
                    &worker,
                    &prompt,
                    history,
                    settings,
                    &cancelled,
                    &mut chat,
                    |fragment, seq| {
                        let _ = app.emit("local-generation-delta", DeltaEvent {
                            generation_id: id_for_thread.generation_id.clone(),
                            session_id: id_for_thread.session_id.clone(),
                            stream_epoch: id_for_thread.stream_epoch.clone(),
                            text: fragment.to_owned(),
                            persisted_seq: seq.to_owned(),
                        });
                        Ok(())
                    },
                    |report| {
                        let snapshot = runtime.state.lock().ok().map(|mut state| {
                            let mut snapshot = crate::performance::merge_report(
                                &state.performance,
                                &id_for_thread.generation_id,
                                &id_for_thread.session_id,
                                report,
                            );
                            snapshot.model_sha256 = Some(metric_model_sha256.clone());
                            snapshot.context_length = Some(metric_context_length);
                            state.performance = snapshot.clone();
                            snapshot
                        });
                        if let Some(snapshot) = snapshot {
                            if let Ok(mut core) = metrics_core.lock() {
                                core.update_performance(snapshot);
                            }
                        }
                        let _ = app.emit("local-generation-metrics", MetricsEvent {
                            generation_id: id_for_thread.generation_id.clone(),
                            session_id: id_for_thread.session_id.clone(),
                            stream_epoch: id_for_thread.stream_epoch.clone(),
                            report: report.to_owned(),
                        });
                    },
                )
            })();
            let state = if result.is_ok() {
                GenerationState::Completed
            } else if cancelled.load(Ordering::Acquire) {
                GenerationState::Cancelled
            } else {
                GenerationState::Failed
            };
            let terminal_error = if result.is_ok() {
                chat.finish_resident_turn()
            } else {
                chat.finish(state)
            }.err().map(|e| format!("SQLite: {e:?}"));
            if terminal_error.is_some() {
                if let Ok(mut resident) = runtime.resident.lock() { resident.take(); }
            }
            let terminal_failed = terminal_error.is_some();
            let error = result.err().or(terminal_error);
            let final_state = if terminal_failed { "failed".to_owned() } else {
                format!("{state:?}").to_ascii_lowercase()
            };
            runtime.clear(&id_for_thread.generation_id);
            let _ = app.emit("local-generation-terminal", TerminalEvent {
                generation_id: id_for_thread.generation_id.clone(),
                session_id: id_for_thread.session_id.clone(),
                stream_epoch: id_for_thread.stream_epoch.clone(),
                state: final_state,
                error,
            });
        });
        match launch {
            Ok(join) => {
                let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
                if let Some(job) = &mut state.job {
                    if job.id.generation_id == id.generation_id { job.join = Some(join); }
                }
                Ok(id)
            }
            Err(error) => {
                self.clear(&id.generation_id);
                Err(format!("worker thread start failed: {error}"))
            }
        }
    }

    fn clear(&self, generation: &str) {
        if let Ok(mut state) = self.state.lock() {
            if state.job.as_ref().is_some_and(|job| job.id.generation_id == generation) {
                // A finished thread may drop its own JoinHandle; never join self.
                state.job.take();
            }
        }
    }

    pub fn stop_all(&self) -> Result<(), String> {
        let join = {
            let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
            state.stopping = true;
            state.job.as_mut().and_then(|job| {
                job.cancelled.store(true, Ordering::Release);
                job.join.take()
            })
        };
        if let Some(join) = join {
            join.join().map_err(|_| "local worker thread failed")?;
        }
        self.resident.lock().map_err(|_| "resident runtime unavailable")?.take();
        Ok(())
    }

    fn run_resident(
        &self, model: &Path, worker: &Path, prompt: &str, history: Vec<Turn>,
        settings: InferenceSettings, cancelled: &AtomicBool, chat: &mut LocalChat,
        delta: impl FnMut(&str, &str) -> Result<(), String>,
        mut metrics: impl FnMut(&str),
    ) -> Result<(), String> {
        if cancelled.load(Ordering::Acquire) { return Err("stage=cancelled: exchange cancelled".into()); }
        // Extract per-generation wire params before settings moves into spawn.
        let response_mode = settings.response_mode;
        let system_prompt = settings.system_prompt.clone();
        let sampling = settings.sampling;
        let mut cached = self.resident.lock().map_err(|_| "resident runtime unavailable")?.take();
        let mut resident = if cached.as_mut().is_some_and(|current| current.alive()) {
            cached.take().expect("checked resident")
        } else {
            drop(cached);
            ResidentWorker::spawn(model, worker, settings)?
        };
        resident.prepare(cancelled, &mut metrics)?;
        resident.generate(
            prompt, history, response_mode,
            (!system_prompt.is_empty()).then_some(system_prompt.as_str()), Some(sampling),
            cancelled, chat, delta, &mut metrics,
        )?;
        // The success-only terminal is behind every delta; the worker is idle
        // with no per-turn context. Errors return before caching, invoking Drop.
        *self.resident.lock().map_err(|_| "resident runtime unavailable")? = Some(resident);
        Ok(())
    }
}

/// Read only completed, owned turns through existing Core policy gates. History
/// is chronological in storage. Keep the latest bounded pairs, not oldest ones.
fn conversation_history(core: &mut Core, session_id: &str, prompt: &str) -> Result<Vec<Turn>, String> {
    use drm_contracts::dto::ReadHistoryParams;
    let mut ids = std::collections::VecDeque::new();
    let mut after = None;
    for page in 0..128 {
        let request = OperationRequest {
            contract_version: drm_contracts::CONTRACT_VERSION.into(),
            operation_id: fresh_id("context-history"),
            request: Command::ReadHistory(ReadHistoryParams {
                session_id: session_id.into(), limit: 128, after: after.clone(),
            }),
        };
        let entries = match core.submit_process_history(request).map_err(|e| format!("history: {e:?}"))? {
            CoreReply::Completed(CoreResult::History(entries)) => entries,
            _ => return Err("unexpected history response".into()),
        };
        for entry in &entries {
            if entry.state == GenerationState::Completed {
                if ids.len() == MAX_HISTORY { ids.pop_front(); }
                ids.push_back(entry.generation_id.clone());
            }
        }
        if entries.len() < 128 { break; }
        if page == 127 { return Err("Session history exceeds context scan limit; start a new session".into()); }
        after = entries.last().map(|entry| entry.generation_id.clone());
    }
    // Batch read all collected IDs in a single storage round-trip instead of
    // N individual submit_process_generation calls (each of which performs two
    // storage round-trips plus policy grant/revoke). Records return in request
    // order (newest first); ownership is enforced inside the storage transaction.
    let id_vec: Vec<String> = ids.into_iter().rev().collect();
    if id_vec.is_empty() {
        return Ok(Vec::new());
    }
    let records = core
        .submit_process_generations_batch(id_vec)
        .map_err(|e| format!("history batch: {e:?}"))?;
    let mut bytes = prompt.len();
    let mut history = Vec::new();
    for record in records {
        if record.session_id != session_id { return Err("context session identity mismatch".into()); }
        if record.state != GenerationState::Completed || record.prompt.is_empty() || record.text.is_empty() { continue; }
        let Some(answer) = assistant_context(&record.text) else { continue; };
        let Some(next) = bytes.checked_add(record.prompt.len()).and_then(|n| n.checked_add(answer.len())) else { break; };
        if next > MAX_PROMPT_BYTES { break; }
        bytes = next;
        history.push(Turn { user: record.prompt, assistant: answer.to_owned() });
    }
    history.reverse();
    Ok(history)
}

pub(super) struct Stage(pub(super) PathBuf);

#[cfg(windows)]
pub(super) fn open_local_model(path: &Path) -> Result<File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    valid_model(path)?;
    // FILE_SHARE_READ only: keep the original file read-only and deny writes/deletion while decoding.
    OpenOptions::new().read(true).share_mode(1).open(path)
        .map_err(|e| format!("open selected GGUF: {e}"))
}

#[cfg(test)]
impl Stage {
    fn new_at(
        model: &Path,
        cancelled: &AtomicBool,
        on_metrics: &mut impl FnMut(&str),
        path: PathBuf,
    ) -> Result<Self, String> {
        fs::create_dir(&path).map_err(|e| e.to_string())?;
        let stage = Stage(path);
        let ro = stage.0.join("ro");
        let rw = stage.0.join("rw");
        fs::create_dir(&ro).map_err(|e| e.to_string())?;
        fs::create_dir(&rw).map_err(|e| e.to_string())?;
        use std::io::{Read, Write};
        let mut source = File::open(model).map_err(|e| format!("staging source: {e}"))?;
        let total = source.metadata().map_err(|e| format!("staging metadata: {e}"))?.len();
        let mut copied = 0u64;
        let mut last_report = Instant::now();
        on_metrics(&format!("stage=staging bytes=0 total={total}"));
        let destination = ro.join("model.gguf");
        let mut target = OpenOptions::new().write(true).create_new(true)
            .open(&destination).map_err(|e| e.to_string())?;
        let mut buffer = vec![0u8; 1024 * 1024];
        loop {
            if cancelled.load(Ordering::Acquire) {
                return Err("generation cancelled during staging".into());
            }
            let n = source.read(&mut buffer).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            target.write_all(&buffer[..n]).map_err(|e| format!("staging write at {copied}/{total} bytes: {e}"))?;
            copied += n as u64;
            if copied > total { return Err("GGUF size changed during staging".into()); }
            if last_report.elapsed() >= Duration::from_secs(1) {
                on_metrics(&format!("stage=staging bytes={copied} total={total}"));
                last_report = Instant::now();
            }
        }
        if copied != total { return Err("GGUF size changed during staging".into()); }
        target.sync_all().map_err(|e| format!("staging sync: {e}"))?;
        if cancelled.load(Ordering::Acquire) {
            return Err("generation cancelled during staging".into());
        }
        on_metrics(&format!("stage=staged bytes={copied} total={total}"));
        let mut permissions = target.metadata().map_err(|e| e.to_string())?.permissions();
        permissions.set_readonly(true);
        fs::set_permissions(destination, permissions).map_err(|e| e.to_string())?;
        // A stop can arrive after the final read or from a progress callback.
        // Never hand the staged model to the worker in that case; Drop cleans it.
        if cancelled.load(Ordering::Acquire) {
            return Err("generation cancelled during staging".into());
        }
        Ok(stage)
    }
}


#[cfg(test)]
mod update_admission_regressions {
    use super::*;

    #[test]
    fn updating_blocks_other_updates_and_settings_until_released() {
        let runtime = LocalInference::default();
        runtime.begin_update().unwrap();
        assert!(runtime.begin_update().is_err());
        assert!(runtime.configure(InferenceSettings::default()).is_err());
        runtime.end_update();
        assert!(runtime.configure(InferenceSettings::default()).is_ok());
        runtime.begin_update().unwrap();
        runtime.end_update();
    }
}

#[cfg(test)]
mod stage_regressions {
    use super::*;

    #[test]
    fn cancellation_after_final_staging_metrics_rejects_and_removes_copy() {
        let root = std::env::temp_dir().join(fresh_id("drm-stage-regression"));
        fs::create_dir(&root).expect("create isolated fixture directory");
        let model = root.join("fixture.gguf");
        fs::write(&model, vec![0x47u8; 128]).expect("write isolated fixture");
        let stage_dir = root.join("stage");
        let cancelled = AtomicBool::new(false);
        let mut saw_final_stage = false;

        let result = Stage::new_at(&model, &cancelled, &mut |event| {
            if event.starts_with("stage=staged bytes=") {
                saw_final_stage = true;
                cancelled.store(true, Ordering::Release);
            }
        }, stage_dir.clone());

        assert!(saw_final_stage, "copy must reach final staging callback");
        assert!(
            matches!(result, Err(ref e) if e == "generation cancelled during staging"),
            "cancellation after EOF must prevent worker admission"
        );
        assert!(!stage_dir.exists(), "staged GGUF must be removed after cancellation");
        fs::remove_dir_all(root).expect("clean isolated fixture");
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let model = self.0.join("ro").join("model.gguf");
        if let Ok(metadata) = fs::metadata(&model) {
            let mut permissions = metadata.permissions();
            permissions.set_readonly(false);
            let _ = fs::set_permissions(&model, permissions);
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Distinguish cancellation from a DRMF failure without claiming that the
/// native model load succeeded. No text is ever written to binary stderr.
#[cfg(test)]
fn classify_exchange_failure(cancelled: bool, saw_delta: bool) -> &'static str {
    if cancelled {
        "cancelled"
    } else if saw_delta {
        "drmf_after_first_delta"
    } else {
        "model_load_or_drmf_handshake"
    }
}

#[cfg(test)]
mod exchange_failure_regressions {
    use super::classify_exchange_failure;

    #[test]
    fn pre_delta_failure_never_claims_successful_model_load() {
        assert_eq!(
            classify_exchange_failure(false, false),
            "model_load_or_drmf_handshake"
        );
        assert_eq!(
            classify_exchange_failure(false, true),
            "drmf_after_first_delta"
        );
        assert_eq!(classify_exchange_failure(true, true), "cancelled");
    }
}

/// Headless installed-product acceptance. Uses the identical resident CPU worker,
/// ordered local streaming and Core-owned SQLite path as the Desktop command, but never
/// treats the fixture as a public release or a graphical UI test.
pub fn verify_installed_cpu(
    core: &Arc<Mutex<Core>>, model: &Path,
) -> Result<Vec<(String, String, String)>, String> {
    valid_model(model)?;
    let worker = worker_binary(BackendMode::Cpu)?;
    let runtime = LocalInference::default();
    runtime.select_model(model.display().to_string())?;
    let mut records = Vec::new();
    for stop_after_first_delta in [false, true] {
        let identity = StartedGeneration {
            generation_id: fresh_id("accept"),
            session_id: "product-acceptance".into(),
            stream_epoch: fresh_id("epoch"),
        };
        let prompt = "Once upon a time";
        let (mut chat, history) = {
            let mut core = core.lock().map_err(|_| "core unavailable")?;
            let history = conversation_history(&mut core, &identity.session_id, prompt)?;
            if history.len() != usize::from(stop_after_first_delta) {
                return Err("owned context history mismatch".into());
            }
            let chat = core.start_process_local_chat(
                identity.generation_id.clone(), identity.session_id.clone(),
                identity.stream_epoch.clone(), prompt.into(),
            ).map_err(|e| format!("SQLite admission: {e:?}"))?;
            (chat, history)
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        if stop_after_first_delta {
            runtime.state.lock().map_err(|_| "local state unavailable")?.job = Some(Job {
                id: identity.clone(), cancelled: Arc::clone(&cancelled), join: None,
            });
        }
        let mut text = String::new();
        let mut fragments = 0usize;
        let mut warm = false;
        let result = runtime.run_resident(model, &worker, prompt, history, InferenceSettings::default(), &cancelled, &mut chat, |fragment, _seq| {
            if !fragment.is_empty() {
                text.push_str(fragment);
                fragments += 1;
            }
            if stop_after_first_delta && fragments == 1 {
                let request = OperationRequest {
                    contract_version: drm_contracts::CONTRACT_VERSION.into(),
                    operation_id: "accept-stop".into(),
                    request: Command::CancelGeneration(CancelGenerationParams {
                        generation_id: identity.generation_id.clone(),
                        session_id: identity.session_id.clone(),
                        stream_epoch: identity.stream_epoch.clone(),
                    }),
                };
                let acknowledgement = runtime.cancel(&request)?
                    .ok_or("Stop was not routed to the active local generation")?;
                if !matches!(acknowledgement.outcome, CancellationOutcome::Requested) {
                    return Err("Stop was not acknowledged".into());
                }
            }
            Ok(())
        }, |report| { if report.contains("warm_model=1") { warm = true; } });
        runtime.clear(&identity.generation_id);
        if warm != stop_after_first_delta { return Err("resident warm/cold acceptance mismatch".into()); }
        if fragments == 0 || text.trim().is_empty() {
            return Err(format!("CPU model generated no persisted fragments: {result:?}"));
        }
        let expected = if stop_after_first_delta {
            if !cancelled.load(Ordering::Acquire)
                || !matches!(&result, Err(error) if error == "stage=cancelled: exchange cancelled" || error == "stage=cancelled: exchange cancelled or expired") {
                return Err(format!("Stop did not terminate resident generation: {result:?}"));
            }
            GenerationState::Cancelled
        } else {
            result?;
            GenerationState::Completed
        };
        if expected == GenerationState::Completed { chat.finish_resident_turn() }
        else { chat.finish(expected) }.map_err(|e| format!("SQLite terminal: {e:?}"))?;
        records.push((identity.generation_id, text,
            format!("{expected:?}").to_ascii_lowercase()));
    }
    runtime.stop_all()?;
    Ok(records)
}

#[cfg(test)]
mod runtime_selection_tests {
    use super::*;
    #[test]
    fn cpu_prefers_split_runtime_and_vulkan_never_uses_cpu_only() {
        let dir = std::env::temp_dir().join(fresh_id("runtime-selection"));
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("drmLLMstudio.exe");
        let cpu = dir.join(CPU_WORKER);
        let legacy = dir.join(WORKER);
        fs::write(&cpu, b"fixture").unwrap();
        assert_eq!(select_worker(&exe, BackendMode::Cpu).unwrap(), cpu);
        assert!(select_worker(&exe, BackendMode::Vulkan).is_err());
        assert!(select_worker(&exe, BackendMode::Auto).is_err());
        fs::write(&legacy, b"fixture").unwrap();
        assert_eq!(select_worker(&exe, BackendMode::Auto).unwrap(), legacy);
        fs::remove_file(cpu).unwrap();
        assert_eq!(select_worker(&exe, BackendMode::Cpu).unwrap(), legacy);
        fs::remove_dir_all(dir).unwrap();
    }
}
