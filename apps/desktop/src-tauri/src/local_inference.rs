//! Product First: actual CPU GGUF generation in a separate *local* process.
//! The user explicitly selects the GGUF. This is not a trusted AppContainer
//! launch, signed release or security gate PASS. Never execute arbitrary argv.
use drm_composition::{Core, CoreReply, CoreResult, LocalChat};
use drm_llm::local_wire::{assistant_context, ResponseMode, Turn, MAX_HISTORY, MAX_PROMPT_BYTES};
use crate::resident_worker::ResidentWorker;
use drm_contracts::{
    dto::{CancelGenerationParams, CancelGenerationResult, CancellationOutcome, Command, OperationRequest},
    GenerationState,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command as ProcessCommand, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const BUILD: &str = "drm-protected-stdio-v1";
const WORKER: &str = "drm-stdio-local-worker.exe";


#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub name: String,
    pub size_bytes: String,
    pub architecture: Option<String>,
    pub context_length: Option<u64>,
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
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceSettings {
    pub backend: BackendMode,
    pub context: u32,
    pub max_new_tokens: u32,
    pub threads: u32,
    pub gpu_layers: u32,
    #[serde(default)]
    pub response_mode: ResponseMode,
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
        {
            return Err("Invalid inference settings".into());
        }
        Ok(self)
    }
}

#[derive(Default)]
struct State {
    model: Option<PathBuf>,
    job: Option<Job>,
    settings: InferenceSettings,
    stopping: bool,
    updating: bool,
}

#[derive(Default)]
pub struct LocalInference {
    state: Mutex<State>,
    resident: Mutex<Option<ResidentWorker>>,
}

fn worker_binary() -> Result<PathBuf, String> {
    if !cfg!(windows) { return Err("Local CPU worker is Windows-only".into()); }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let worker = exe.with_file_name(WORKER);
    if !worker.is_file() {
        return Err("CPU worker is missing from this installation".into());
    }
    Ok(worker)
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
    let blob = path.file_name().and_then(|x| x.to_str()).and_then(|x| x.strip_prefix("sha256-")).is_some_and(|x| x.len() == 64 && x.bytes().all(|c| c.is_ascii_hexdigit()));
    if !path.is_absolute()
        || !(blob || path.extension().and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("gguf")))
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

    pub fn configure(&self, settings: InferenceSettings) -> Result<InferenceSettings, String> {
        let settings = settings.validated()?;
        let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
        if state.job.is_some() {
            return Err("Stop the active generation before changing settings".into());
        }
        if state.stopping || state.updating { return Err("runtime is shutting down or updating".into()); }
        // A per-turn response policy does not alter model placement or context.
        if (InferenceSettings { response_mode: settings.response_mode, ..state.settings }) != settings {
            self.resident.lock().map_err(|_| "resident runtime unavailable")?.take();
        }
        state.settings = settings;
        Ok(settings)
    }

    pub fn available(&self) -> bool {
        let has_model = self.state.lock().is_ok_and(|s| s.model.is_some());
        has_model && worker_binary().is_ok()
    }

    pub fn select_model(&self, path: String) -> Result<ModelInfo, String> {
        let selected = PathBuf::from(path);
        let info = valid_model(&selected)?;
        validate_model_kind(&selected)?;
        worker_binary()?;
        let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
        if state.job.is_some() {
            return Err("Stop the active generation before changing models".into());
        }
        let name = selected.file_name()
            .and_then(|v| v.to_str())
            .ok_or("Invalid model filename")?.to_owned();
        if state.stopping || state.updating { return Err("runtime is shutting down or updating".into()); }
        if state.model.as_ref() != Some(&selected) {
            self.resident.lock().map_err(|_| "resident runtime unavailable")?.take();
        }
        state.model = Some(selected.clone());
        let architecture = fs::File::open(&selected).ok().and_then(|file| drm_llm::gguf::inspect_architecture(&mut std::io::BufReader::new(file)).ok().flatten());
        let vision_candidates = selected.parent().into_iter().flat_map(|dir| [Some(dir), dir.parent()]).flatten().filter_map(|dir| fs::read_dir(dir).ok()).flatten().take(512).filter_map(Result::ok).filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file())).filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.to_ascii_lowercase().ends_with(".gguf") || !vision_family_matches(&selected.file_name()?.to_string_lossy(), &name) { return None; }
            let file = fs::File::open(entry.path()).ok()?;
            let arch = drm_llm::gguf::inspect_architecture(&mut std::io::BufReader::new(file)).ok().flatten()?;
            drm_llm::gguf::is_projector_architecture(&arch).then(|| entry.path().to_string_lossy().into_owned())
        }).collect();
        let context_length = architecture.as_deref().and_then(|arch| {
            let file = fs::File::open(&selected).ok()?;
            drm_llm::gguf::inspect_context_length(&mut std::io::BufReader::new(file), arch)
        });
        Ok(ModelInfo { context_length, name, size_bytes: info.len().to_string(), mode: "local-resident", architecture, vision_candidates })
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
        let worker = worker_binary()?;
        let id = StartedGeneration {
            generation_id: fresh_id("gen"),
            session_id,
            stream_epoch: fresh_id("epoch"),
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let (model, settings) = {
            let mut state = self.state.lock().map_err(|_| "runtime unavailable")?;
            if state.stopping || state.updating { return Err("runtime is shutting down or updating".into()); }
            if state.job.is_some() { return Err("Another generation is active".into()); }
            let model = state.model.clone().ok_or("Select a GGUF first")?;
            valid_model(&model)?;
            validate_model_kind(&model)?;
            state.job = Some(Job { id: id.clone(), cancelled: Arc::clone(&cancelled), join: None });
            (model, state.settings)
        };
        let (chat, history) = match (|| -> Result<(LocalChat, Vec<Turn>), String> {
            let mut core = core.lock().map_err(|_| "core unavailable".to_owned())?;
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
        let id_for_thread = id.clone();
        let launch = thread::Builder::new().name("drm-local-worker".into()).spawn(move || {
            let mut chat = chat;
            let result = runtime.run_resident(&model, &worker, &prompt, history, settings, &cancelled, &mut chat, |fragment, seq| {
                let _ = app.emit("local-generation-delta", DeltaEvent {
                    generation_id: id_for_thread.generation_id.clone(),
                    session_id: id_for_thread.session_id.clone(),
                    stream_epoch: id_for_thread.stream_epoch.clone(),
                    text: fragment.to_owned(),
                    persisted_seq: seq.to_owned(),
                });
                Ok(())
            }, |report| {
                let _ = app.emit("local-generation-metrics", MetricsEvent {
                    generation_id: id_for_thread.generation_id.clone(),
                    session_id: id_for_thread.session_id.clone(),
                    stream_epoch: id_for_thread.stream_epoch.clone(),
                    report: report.to_owned(),
                });
            });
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
        let mut cached = self.resident.lock().map_err(|_| "resident runtime unavailable")?.take();
        let mut resident = if cached.as_mut().is_some_and(|current| current.alive()) {
            cached.take().expect("checked resident")
        } else {
            drop(cached);
            ResidentWorker::spawn(model, worker, settings)?
        };
        resident.prepare(cancelled, &mut metrics)?;
        resident.generate(prompt, history, settings.response_mode, cancelled, chat, delta, &mut metrics)?;
        // The success-only terminal is behind every delta; the worker is idle
        // with no per-turn context. Errors return before caching, invoking Drop.
        *self.resident.lock().map_err(|_| "resident runtime unavailable")? = Some(resident);
        Ok(())
    }
}

/// Read only completed, owned turns through existing Core policy gates. History
/// is chronological in storage. Keep the latest bounded pairs, not oldest ones.
fn conversation_history(core: &mut Core, session_id: &str, prompt: &str) -> Result<Vec<Turn>, String> {
    use drm_contracts::dto::{ReadGenerationParams, ReadHistoryParams};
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
    let mut bytes = prompt.len();
    let mut history = Vec::new();
    for generation_id in ids.into_iter().rev() {
        let request = OperationRequest {
            contract_version: drm_contracts::CONTRACT_VERSION.into(),
            operation_id: fresh_id("context-turn"),
            request: Command::ReadGeneration(ReadGenerationParams { generation_id }),
        };
        let record = match core.submit_process_generation(request).map_err(|e| format!("history turn: {e:?}"))? {
            CoreReply::Completed(CoreResult::HistoricalGeneration(record)) => record,
            _ => return Err("unexpected context response".into()),
        };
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

impl Stage {
    fn new(model: &Path, cancelled: &AtomicBool, on_metrics: &mut impl FnMut(&str)) -> Result<Self, String> {
        Self::new_at(model, cancelled, on_metrics, std::env::temp_dir().join(fresh_id("drm-local-stage")))
    }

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

fn run_worker(
    model: &Path, worker: &Path, prompt: &str, settings: InferenceSettings,
    cancelled: &AtomicBool, chat: &mut LocalChat,
    mut on_delta: impl FnMut(&str, &str) -> Result<(), String>,
    mut on_metrics: impl FnMut(&str),
) -> Result<(), String> {
    #[cfg(windows)]
    let _model_guard = open_local_model(model)?;
    #[cfg(windows)]
    let stage = {
        let path = std::env::temp_dir().join(fresh_id("drm-local-stage"));
        fs::create_dir(&path).map_err(|e| e.to_string())?;
        let stage = Stage(path);
        fs::create_dir(stage.0.join("rw")).map_err(|e| e.to_string())?;
        on_metrics("stage=direct_model_read");
        stage
    };
    #[cfg(not(windows))]
    let stage = Stage::new(model, cancelled, &mut on_metrics)
        .map_err(|error| format!("stage=staging_failed: {error}"))?;
    if cancelled.load(Ordering::Acquire) { return Err("generation cancelled".into()); }
    let mut command = ProcessCommand::new(worker);
    command
        .current_dir(stage.0.join("rw"))
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("DRM_LOCAL_BACKEND", settings.backend.worker_value())
        .env("DRM_LOCAL_CONTEXT", settings.context.to_string())
        .env("DRM_LOCAL_OUTPUT_TOKENS", settings.max_new_tokens.to_string())
        .env("DRM_LOCAL_THREADS", settings.threads.to_string())
        .env("DRM_LOCAL_GPU_LAYERS", settings.gpu_layers.to_string());
    #[cfg(windows)]
    command.env("DRM_LOCAL_MODEL_PATH", model);
    // Retain a clear worker environment in production. Forward only the
    // opt-in, absolute-path acceptance report used by Windows CI, otherwise
    // the worker cannot emit its separate engineering diagnostics.
    if let Some(report) = std::env::var_os("DRM_LOCAL_ACCEPT_REPORT") {
        let path = PathBuf::from(report);
        if !path.is_absolute() {
            return Err("CPU worker diagnostic report path must be absolute".into());
        }
        command.env("DRM_LOCAL_ACCEPT_REPORT", path);
    }
    on_metrics("stage=worker_spawn");
    let mut child = command
        .spawn()
        .map_err(|e| format!("stage=worker_spawn_failed: {e}"))?;
    let (Some(input), Some(output), Some(control)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        if child.wait().is_err() { std::process::abort(); }
        return Err("worker pipes missing".into());
    };
    on_metrics("stage=worker_spawned awaiting_model_and_first_delta");
    // The local worker loads its GGUF before the first DRMF generation delta.
    // Only the native worker may attest to a completed model load.
    let mut first_delta = true;
    let mut scope_ok = false;
    let deadline = Instant::now() + Duration::from_secs(300);
    let result = drm_llm::pipe_transport::exchange_streamed_owned(
        input, control, output, BUILD, prompt, 1, settings.max_new_tokens, deadline,
        || cancelled.load(Ordering::Acquire),
        |fragment| {
            let snapshot = chat.append(fragment).map_err(|e| format!("durable delta: {e:?}"))?;
            if first_delta && !fragment.is_empty() {
                first_delta = false;
                on_metrics("stage=first_persisted_delta");
            }
            on_delta(fragment, &snapshot.persisted_through_seq.to_string())
        },
        |completed| {
            if completed {
                let until = Instant::now() + Duration::from_secs(5);
                loop {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            scope_ok = status.success();
                            return Ok(());
                        }
                        Ok(None) if Instant::now() < until => {
                            thread::sleep(Duration::from_millis(10));
                        }
                        _ => break,
                    }
                }
            }
            // The local worker is a single direct child. Do not report Job
            // containment; always reap it before dropping staging files.
            let _ = child.kill();
            match child.wait() {
                Ok(_) => Ok(()),
                Err(_) => {
                    // Scoped readers must never outlive an unreaped process.
                    std::process::abort();
                }
            }
        },
    );
    let report = fs::read_to_string(stage.0.join("rw").join("generation-metrics.txt"))
        .ok().filter(|report| report.len() <= 2048);
    if let Some(ref report) = report { on_metrics(report); }
    let result = result.map_err(|error| {
        let stage = classify_exchange_failure(
            cancelled.load(Ordering::Acquire),
            !first_delta,
        );
        format!("stage={stage}: {error}")
    })?;
    if !scope_ok {
        return Err("stage=worker_exit: CPU worker exited without a successful terminal".into());
    }
    if result.is_empty() {
        return Err("stage=empty_generation: model generated no text".into());
    }
    if let Some(report) = report {
        on_metrics(&format!("stage=terminal_success\n{report}"));
    } else {
        on_metrics("stage=terminal_success");
    }
    Ok(())
}

/// Headless installed-product acceptance. Uses the identical resident CPU worker,
/// ordered local streaming and Core-owned SQLite path as the Desktop command, but never
/// treats the fixture as a public release or a graphical UI test.
pub fn verify_installed_cpu(
    core: &Arc<Mutex<Core>>, model: &Path,
) -> Result<Vec<(String, String, String)>, String> {
    valid_model(model)?;
    let worker = worker_binary()?;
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
