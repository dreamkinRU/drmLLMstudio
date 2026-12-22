#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use drm_composition::{history_record_dto, Core, CoreError, CoreReply, CoreResult};
use drm_contracts::{
    dto::{
        CancelGenerationParams, CancelGenerationResult, Command, HistoryEntry, HistoryPage,
        HistoryRecord, HardwarePassport, GpuInfo, OperationRequest, ReadHistoryParams,
        StatusResult, StructuredError,
    },
    RetryDisposition, CONTRACT_VERSION,
};
use drm_policy::{Action, Grant, Scope};
use drm_resources::Budget;
use drm_storage::StorageError;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

mod local_inference;
mod resident_worker;
mod portable_update;

const CALLER: &str = "desktop-diagnostics";

/** Host-originated errors preserve domain identity. A failed IPC connection
 * is classified by the TypeScript adapter, never by the native host. */
fn host_read_error(
    operation: &str, code: &str, category: &str, retry: RetryDisposition, message: &str,
) -> StructuredError {
    StructuredError {
        code: code.into(),
        category: category.into(),
        operation_id: operation.into(),
        message: message.into(),
        retry,
        state_impact: "none".into(),
        suggested_action: None,
        diagnostic_id: None,
    }
}

fn host_unavailable(operation: &str) -> StructuredError {
    host_read_error(
        operation, "core.unavailable", "core", RetryDisposition::Manual,
        "The requested local operation is unavailable.",
    )
}

fn core_read_error(operation: &str, failure: CoreError) -> StructuredError {
    match failure {
        // SQLite does not distinguish absent from foreign-owned rows. Neither
        // should the public IPC error: do not disclose another user's history.
        CoreError::StorageFailure(StorageError::Missing | StorageError::AccessDenied) => {
            host_read_error(operation, "storage.not_found", "storage", RetryDisposition::Forbidden,
                "The requested local record was not found.")
        }
        CoreError::StorageFailure(StorageError::Database) => host_read_error(
            operation, "storage.unavailable", "storage", RetryDisposition::Manual,
            "Local storage is unavailable.",
        ),
        CoreError::StorageFailure(StorageError::InvalidInput) => {
            host_read_error(operation, "contract.invalid_params", "contract", RetryDisposition::Forbidden,
                "The local read parameters are invalid.")
        }
        CoreError::Policy(_) => host_read_error(
            operation, "policy.denied", "policy", RetryDisposition::Forbidden,
            "The local read was denied.",
        ),
        _ => host_unavailable(operation),
    }
}

#[derive(Debug)]
enum HostReadFailure {
    InvalidInput,
    Core(CoreError),
    Internal,
}

impl HostReadFailure {
    fn structured(self, operation: &str) -> StructuredError {
        match self {
            Self::InvalidInput => host_read_error(
                operation, "contract.invalid_params", "contract", RetryDisposition::Forbidden,
                "The local read parameters are invalid.",
            ),
            Self::Core(error) => core_read_error(operation, error),
            Self::Internal => host_unavailable(operation),
        }
    }
}

// Existing local self-checks return String and use '?'. The Tauri read
// command boundary instead converts failures to generated StructuredError.
impl From<HostReadFailure> for String {
    fn from(error: HostReadFailure) -> Self {
        format!("{error:?}")
    }
}


#[derive(Clone)]
struct Host(Arc<Mutex<Core>>, Arc<local_inference::LocalInference>);

impl Host {
    fn new() -> Result<Self, String> {
        // Deny resource admission until the later measured planner is available.
        let mut core = Core::new(Budget { ram_bytes: 0, vram_bytes: BTreeMap::new() })
            .map_err(|e| format!("{e:?}"))?;
        core.start().map_err(|e| format!("{e:?}"))?;
        for action in [Action::ReadStatus, Action::ReadHardware] {
            core.configure_grant(CALLER, action, Scope::Global, Some(Grant::Allow))
                .map_err(|e| format!("{e:?}"))?;
        }
        Ok(Self(Arc::new(Mutex::new(core)), Arc::new(local_inference::LocalInference::default())))
    }

    fn query(&self, command: Command) -> Result<CoreResult, String> {
        let operation_id = match command {
            Command::GetStatus => "desktop-status",
            Command::HardwareSnapshot => "desktop-hardware",
            Command::ReadHistory(_) => "desktop-history",
            _ => return Err("unsupported diagnostic command".into()),
        };
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id: operation_id.into(),
            request: command,
        };
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        match core.submit(CALLER, request).map_err(|e| format!("{e:?}"))? {
            CoreReply::Completed(result) => Ok(result),
            _ => Err("unexpected core response".into()),
        }
    }

    /// Trusted-host only; no Tauri command issues or accepts a launch permit.
    /// A diagnostic build without a compiled policy anchor always fails closed.
    #[cfg(windows)]
    #[allow(dead_code)]
    fn prepare_protected_release(
        policy: &[u8], manifest: &[u8], sbom: &[u8],
        sources: &BTreeMap<String, PathBuf>, fresh_root: &std::path::Path,
    ) -> Result<drm_launch_trust::ProtectedSession, String> {
        drm_launch_trust::issue(policy, manifest, sbom, sources, fresh_root)
            .map(|permit| permit.consume())
            .map_err(|e| e.0.to_string())
    }

    fn status(&self) -> Result<StatusResult, String> {
        match self.query(Command::GetStatus)? {
            CoreResult::Status(value) => Ok(StatusResult {
                state: value.state.as_str().to_owned(),
                model_required: value.model_required,
                inference_available: self.1.available(),
                app_version: None,
                release_tag: None,
                update_result: None,
            }),
            _ => Err("unexpected status response".into()),
        }
    }

    fn hardware(&self) -> Result<HardwarePassport, String> {
        match self.query(Command::HardwareSnapshot)? {
            CoreResult::Hardware(value) => Ok(HardwarePassport {
                cpu: value.cpu_brand,
                logical_cpus: value.logical_cpus.and_then(|n| u32::try_from(n).ok()),
                ram_total_bytes: value.ram_total_bytes.map(|n| n.to_string()),
                ram_available_bytes: value.ram_available_bytes.map(|n| n.to_string()),
                gpus: value.gpus.map(|adapters| {
                    adapters
                        .into_iter()
                        .map(|gpu| GpuInfo {
                            name: gpu.name,
                            dedicated_bytes: gpu.dedicated_bytes.map(|n| n.to_string()),
                            software: gpu.software,
                        })
                        .collect()
                }),
                os: value.os,
                architecture: value.architecture.into(),
            }),
            _ => Err("unexpected hardware response".into()),
        }
    }

    /// List sessions for the authenticated local Windows account only.
    fn sessions(&self) -> Result<Vec<String>, String> {
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        Self::ensure_storage(&mut core)?;
        core.list_process_sessions().map_err(|e| format!("{e:?}"))
    }

    fn ensure_storage(core: &mut Core) -> Result<(), String> {
        if !core.storage_active() {
            let base = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            let dir = base.join("drmLLMstudio");
            std::fs::create_dir_all(&dir).map_err(|_| "storage directory unavailable")?;
            core.activate_storage(dir.join("history.sqlite3"))
                .map_err(|e| format!("{e:?}"))?;
        }
        Ok(())
    }

    /// Local durable history read. Storage activates lazily on first use under
    /// the OS app-data directory; local CPU mode reuses the same owned sessions.
    fn history(&self, session_id: String, limit: u32, after: Option<String>) -> Result<Vec<HistoryEntry>, HostReadFailure> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
            || !(1..=1024).contains(&limit)
            || after.as_ref().is_some_and(|cursor| {
                cursor.is_empty()
                    || cursor.len() > 128
                    || cursor.chars().any(char::is_control)
            })
        {
            return Err(HostReadFailure::InvalidInput);
        }
        let mut core = self.0.lock().map_err(|_| HostReadFailure::Internal)?;
        Self::ensure_storage(&mut core).map_err(|_| HostReadFailure::Internal)?;
        // IPC session identifiers are not proof of ownership.
        // Only trusted host configuration may grant history access.
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id: "desktop-history".into(),
            request: Command::ReadHistory(ReadHistoryParams { session_id, limit, after }),
        };
        match core.submit_process_history(request).map_err(HostReadFailure::Core)? {
            CoreReply::Completed(CoreResult::History(entries)) => Ok(entries
                .iter()
                .map(|entry| HistoryEntry {
                    generation_id: entry.generation_id.clone(),
                    state: entry.state,
                    persisted_seq: entry.persisted_seq,
                })
                .collect()),
            _ => Err(HostReadFailure::Internal),
        }
    }

    /// Local CPU stop requests use the owned session/epoch; protected generations
    /// still use the Core deny-default policy. A request is not terminal proof.
    fn cancel_generation(
        &self, session_id: String, generation_id: String,
        stream_epoch: String, operation_id: String,
    ) -> Result<CancelGenerationResult, String> {
        let valid = |value: &str| {
            !value.is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
        };
        if ![&session_id, &generation_id, &stream_epoch, &operation_id]
            .iter().all(|value| valid(value)) {
            return Err("invalid cancellation identity".into());
        }
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id,
            request: Command::CancelGeneration(CancelGenerationParams {
                session_id, generation_id, stream_epoch,
            }),
        };
        if let Some(result) = self.1.cancel(&request)? {
            return Ok(result);
        }
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        match core.submit(CALLER, request).map_err(|error| format!("{error:?}"))? {
            CoreReply::Completed(CoreResult::Cancellation(result)) => Ok(result),
            _ => Err("cancellation not acknowledged".into()),
        }
    }

    /// Idempotent session creation for the authenticated process account.
    fn touch_session(&self, session_id: &str) -> Result<(), String> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err("invalid session id".into());
        }
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        Self::ensure_storage(&mut core)?;
        let caller = Core::process_principal().map_err(|e| format!("{e:?}"))?;
        core.configure_grant(
            &caller,
            Action::CreateSession,
            Scope::Resource(session_id.to_owned()),
            Some(Grant::Allow),
        )
        .map_err(|e| format!("{e:?}"))?;
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id: format!("create-{session_id}"),
            request: Command::CreateSession(drm_contracts::dto::CreateSessionParams {
                session_id: session_id.to_owned(),
            }),
        };
        let result = core.submit(&caller, request);
        core.configure_grant(&caller, Action::CreateSession, Scope::Resource(session_id.to_owned()), None)
            .map_err(|e| format!("{e:?}"))?;
        match result.map_err(|e| format!("{e:?}"))? {
            CoreReply::Completed(CoreResult::SessionCreated { .. }) => Ok(()),
            _ => Err("unexpected core response".into()),
        }
    }

    fn stop(&self) -> Result<(), String> {
        // S06-01 (issue #236, DECISIONS.md clarification 2026-12-21): local processes are
        // host-owned and invisible to Core's shutdown gate. stop_all() MUST run before
        // Core::shutdown(); do not reorder.
        self.1.stop_all()?;
        self.0.lock().map_err(|_| "core unavailable")?
            .shutdown().map_err(|e| format!("{e:?}"))
    }
}

#[tauri::command]
async fn read_status(state: State<'_, Host>, app: tauri::AppHandle) -> Result<StatusResult, StructuredError> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut status = host.status().map_err(|_| host_unavailable("read_status"))?;
        status.app_version = Some(app.package_info().version.to_string());
        status.release_tag = portable_update::release_tag().map(str::to_owned);
        status.update_result = portable_update::last_result();
        Ok(status)
    })
        .await.map_err(|_| host_unavailable("read_status"))?
}

#[tauri::command]
async fn read_hardware(state: State<'_, Host>) -> Result<HardwarePassport, StructuredError> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.hardware().map_err(|_| host_unavailable("read_hardware")))
        .await.map_err(|_| host_unavailable("read_hardware"))?
}

#[tauri::command]
async fn create_session(state: State<'_, Host>, session_id: String) -> Result<String, String> {
    if session_id.len() > 64 || session_id.is_empty()
        || !session_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err("invalid session identity".into());
    }
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        host.touch_session(&session_id)?;
        Ok(session_id)
    })
    .await.map_err(|_| "session creation failed".to_owned())?
}

#[tauri::command]
async fn list_sessions(state: State<'_, Host>) -> Result<Vec<String>, String> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.sessions())
        .await.map_err(|_| "diagnostic task failed".to_owned())?
}

/// Exact set of user-owned persisted generation IDs; no untrusted model access.
#[tauri::command]
async fn read_dialogue_page(
    state: State<'_, Host>,
    session_id: String,
    after: Option<String>,
) -> Result<HistoryPage, StructuredError> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        // The Core's SQLite ownership check happens before each history read.
        // Never reinterpret user-supplied generation IDs as a trust grant.
        let history = host.history(session_id.clone(), 21, after)
            .map_err(|e| e.structured("read_dialogue_page"))?;
        let next_cursor = if history.len() > 20 {
            Some(history[19].generation_id.clone())
        } else {
            None
        };
        let mut entries = Vec::with_capacity(history.len().min(20));
        let mut core = host.0.lock().map_err(|_| host_unavailable("read_dialogue_page"))?;
        for entry in history.into_iter().take(20) {
            let request = OperationRequest {
                contract_version: CONTRACT_VERSION.into(),
                operation_id: "desktop-dialogue-page".into(),
                request: Command::ReadGeneration(drm_contracts::dto::ReadGenerationParams {
                    generation_id: entry.generation_id,
                }),
            };
            let record = match core.submit_process_generation(request)
                .map_err(|e| core_read_error("read_dialogue_page", e))? {
                CoreReply::Completed(CoreResult::HistoricalGeneration(record)) => record,
                _ => return Err(host_unavailable("read_dialogue_page")),
            };
            if record.session_id != session_id {
                return Err(host_read_error("read_dialogue_page", "storage.not_found",
                    "storage", RetryDisposition::Forbidden, "The requested local record was not found."));
            }
            entries.push(history_record_dto(&record));
        }
        Ok(HistoryPage { entries, next_cursor })
    }).await.map_err(|_| host_unavailable("read_dialogue_page"))?
}

#[tauri::command]
async fn read_generation(state: State<'_, Host>, generation_id: String) -> Result<HistoryRecord, StructuredError> {
    if generation_id.is_empty() || generation_id.len() > 128 || generation_id.chars().any(char::is_control) {
        return Err(host_read_error("read_generation", "contract.invalid_params", "contract",
            RetryDisposition::Forbidden, "The generation identifier is invalid."));
    }
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut core = host.0.lock().map_err(|_| host_unavailable("read_generation"))?;
        Host::ensure_storage(&mut core).map_err(|_| host_unavailable("read_generation"))?;
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id: "desktop-read-generation".into(),
            request: Command::ReadGeneration(drm_contracts::dto::ReadGenerationParams { generation_id }),
        };
        match core.submit_process_generation(request)
            .map_err(|e| core_read_error("read_generation", e))? {
            CoreReply::Completed(CoreResult::HistoricalGeneration(record)) => {
                Ok(history_record_dto(&record))
            }
            _ => Err(host_unavailable("read_generation")),
        }
    }).await.map_err(|_| host_unavailable("read_generation"))?
}

#[tauri::command]
async fn read_history(
    state: State<'_, Host>,
    session_id: String,
    limit: u32,
    after: Option<String>,
) -> Result<Vec<HistoryEntry>, StructuredError> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.history(session_id, limit, after)
        .map_err(|e| e.structured("read_history")))
        .await.map_err(|_| host_unavailable("read_history"))?
}

/// Only a typed request; never grant a cancellation to an unowned generation.
#[tauri::command]
async fn cancel_generation(
    state: State<'_, Host>,
    session_id: String, generation_id: String,
    stream_epoch: String, operation_id: String,
) -> Result<CancelGenerationResult, String> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        host.cancel_generation(session_id, generation_id, stream_epoch, operation_id)
    })
    .await
    .map_err(|_| "cancellation task failed".to_owned())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelCandidate {
    name: String,
    path: String,
    size_bytes: String,
}

/// List only local regular GGUF files without following symlinks.
/// Read-only, bounded enumeration; no model is loaded during discovery.
fn ollama_candidates(root: &std::path::Path, files: &mut Vec<ModelCandidate>) {
    for store in [root.join(".ollama/models"), root.join("models"), root.to_path_buf()] {
        let manifests = store.join("manifests");
        let mut stack = vec![(manifests.clone(), 0u8)];
        let mut visited = 0usize;
        while let Some((dir, depth)) = stack.pop() {
            if depth > 12 || visited >= 20000 || files.len() >= 256 { break; }
            let Ok(entries) = std::fs::read_dir(&dir) else { continue; };
            for entry in entries.flatten() {
                visited += 1;
                if visited >= 20000 || files.len() >= 256 { break; }
                let Ok(kind) = entry.file_type() else { continue; };
                if kind.is_dir() { stack.push((entry.path(), depth + 1)); continue; }
                if !kind.is_file() || !entry.metadata().is_ok_and(|m| m.len() <= 1024 * 1024) { continue; }
                let Ok(raw) = std::fs::read(entry.path()) else { continue; };
                let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&raw) else { continue; };
                let Some(layers) = manifest["layers"].as_array() else { continue; };
                for layer in layers {
                    if layer["mediaType"].as_str() != Some("application/vnd.ollama.image.model") { continue; }
                    let Some(digest) = layer["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")) else { continue; };
                    if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) { continue; }
                    let path = store.join("blobs").join(format!("sha256-{digest}"));
                    let Ok(meta) = std::fs::symlink_metadata(&path) else { continue; };
                    if !meta.file_type().is_file() || meta.len() < 64 || local_inference::validate_model_kind(&path).is_err() { continue; }
                    let path_string = path.to_string_lossy().to_string();
                    if files.iter().any(|m| m.path == path_string) { continue; }
                    let manifest_path = entry.path();
                    let name = manifest_path.strip_prefix(&manifests).unwrap_or(&manifest_path).to_string_lossy().replace('\\', "/");
                    files.push(ModelCandidate { name: format!("Ollama: {name}"), path: path_string, size_bytes: meta.len().to_string() });
                }
            }
        }
    }
}

fn discover_model_files(directory: String) -> Result<Vec<ModelCandidate>, String> {
    let root = PathBuf::from(directory.trim());
    if !root.is_absolute() {
        return Err("Укажите абсолютный путь к каталогу GGUF".into());
    }
    let metadata = std::fs::symlink_metadata(&root).map_err(|e| format!("Каталог моделей: {e}"))?;
    if !metadata.file_type().is_dir() {
        return Err("Путь к моделям не является обычным каталогом".into());
    }
    let mut stack = vec![(root.clone(), 0u8)];
    let mut files = Vec::new();
    let mut visited = 0usize;
    'scan: while let Some((folder, depth)) = stack.pop() {
        for entry in std::fs::read_dir(&folder).map_err(|e| format!("Чтение каталога {}: {e}", folder.display()))? {
            visited += 1;
            if visited > 20_000 { return Err("Слишком много файлов в каталоге моделей (лимит 20000)".into()); }
            let entry = entry.map_err(|e| format!("Список моделей: {e}"))?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_symlink() { continue; }
            if kind.is_dir() {
                if depth < 16 { stack.push((entry.path(), depth + 1)); }
                continue;
            }
            if !kind.is_file() || !entry.path().extension().and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("gguf")) { continue; }
            let size = entry.metadata().map_err(|e| e.to_string())?.len();
            if size < 64 { continue; }
            if local_inference::validate_model_kind(&entry.path()).is_err() { continue; }
            files.push(ModelCandidate {
                name: entry.file_name().to_string_lossy().to_string(),
                path: entry.path().to_string_lossy().to_string(),
                size_bytes: size.to_string(),
            });
            if files.len() == 256 { break 'scan; }
        }
    }
    ollama_candidates(&root, &mut files);
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.path.cmp(&b.path)));
    Ok(files)
}

#[tauri::command]
async fn list_local_models(directory: String) -> Result<Vec<ModelCandidate>, String> {
    tauri::async_runtime::spawn_blocking(move || discover_model_files(directory))
        .await.map_err(|e| format!("Поиск GGUF: {e}"))?
}

/// User-selected local file: this is explicitly a Product First CPU mode,
/// NOT an approved protected AppContainer release.
#[tauri::command]
async fn select_local_model(
    state: State<'_, Host>, path: String,
) -> Result<local_inference::ModelInfo, String> {
    let runtime = Arc::clone(&state.1);
    tauri::async_runtime::spawn_blocking(move || runtime.select_model(path))
        .await.map_err(|_| "model selection task failed".to_owned())?
}

#[tauri::command]
async fn configure_local_inference(
    state: State<'_, Host>,
    settings: local_inference::InferenceSettings,
) -> Result<local_inference::InferenceSettings, String> {
    state.1.configure(settings)
}

#[tauri::command]
async fn generate_local(
    state: State<'_, Host>, app: tauri::AppHandle,
    session_id: String, prompt: String,
) -> Result<local_inference::StartedGeneration, String> {
    let runtime = Arc::clone(&state.1);
    let core = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || runtime.start(core, app, session_id, prompt))
        .await.map_err(|_| "local inference task failed".to_owned())?
}

#[tauri::command]
async fn list_preview_releases(app: tauri::AppHandle) -> Result<Vec<portable_update::PreviewInfo>, String> {
    portable_update::list_previews(&app)
}

#[tauri::command]
async fn check_portable_update(app: tauri::AppHandle, tag: Option<String>) -> Result<portable_update::UpdateResult, String> {
    tauri::async_runtime::spawn_blocking(move || portable_update::check(&app, tag))
        .await.map_err(|_| "Update check task failed".to_owned())?
}

#[tauri::command]
async fn update_portable(state: State<'_, Host>, app: tauri::AppHandle, tag: Option<String>) -> Result<portable_update::UpdateResult, String> {
    let runtime = Arc::clone(&state.1);
    runtime.begin_update()?;
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || portable_update::update(&handle, tag))
        .await.map_err(|_| "Portable update task failed".to_owned()).and_then(|r| r);
    if result.as_ref().is_ok_and(|r| r.status == "staged") {
        // The helper waits for the process to exit before touching either EXE.
        // Tauri's Exit handler shuts down the resident worker and Core.
        app.exit(0);
    } else {
        runtime.end_update();
    }
    result
}

fn validate_export_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 128 || name.starts_with('.') || name.contains('/') || name.contains('\\')
        || name.contains("..") || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err("Недопустимое имя файла".into());
    }
    Ok(())
}

#[tauri::command]
async fn save_text_file(app: tauri::AppHandle, name: String, content: String) -> Result<String, String> {
    // Export writes a single text artifact into the app config dir; the file
    // name must be a plain file name (no path traversal).
    if content.len() > 1_048_576 {
        return Err("Файл слишком большой".into());
    }
    validate_export_name(&name)?;
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?.join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&name);
    std::fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

fn self_check() -> Result<(), String> {
    // Atomically claim a private directory, including across simultaneous checks.
    let mut index = 0u32;
    let dir = loop {
        let path = std::env::temp_dir().join(format!("drm-self-check-{}-{index}", std::process::id()));
        match std::fs::create_dir(&path) {
            Ok(()) => break path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                index = index.checked_add(1).ok_or("self-check directories exhausted")?;
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    let result = check_history_database(dir.join("history.sqlite3"));
    let cleanup = std::fs::remove_dir_all(dir).map_err(|e| e.to_string());
    result.and(cleanup)
}

fn check_history_database(path: PathBuf) -> Result<(), String> {
    let host = Host::new()?;
    host.0.lock().map_err(|_| "core unavailable")?.activate_storage(path.clone())
        .map_err(|e| format!("{e:?}"))?;
    let status = host.status()?;
    if status.state != "ready" || status.model_required || status.inference_available {
        return Err("unexpected bootstrap state".into());
    }
    host.hardware()?;
    if host.history("missing".into(), 10, None).is_ok() {
        return Err("missing session unexpectedly exists".into());
    }
    host.touch_session("second")?;
    host.touch_session("self-check")?;
    if host.0.lock().map_err(|_| "core unavailable")?.list_process_sessions()
        .map_err(|e| format!("{e:?}"))? != vec!["second".to_owned(), "self-check".to_owned()] {
        return Err("owned session listing mismatch".into());
    }
    // Owned sessions are authorized only for the current process account.
    if !host.history("second".into(), 10, None)?.is_empty() {
        return Err("unexpected second session history".into());
    }
    let history = host.history("self-check".into(), 10, None)?;
    if !history.is_empty() {
        return Err("unexpected self-check history".into());
    }
    host.stop()?;
    drop(host);
    let reopened = Host::new()?;
    reopened.0.lock().map_err(|_| "core unavailable")?.activate_storage(path)
        .map_err(|e| format!("{e:?}"))?;
    // Ownership persists across reopen; grants are request-local.
    for session in ["second", "self-check"] {
        if !reopened.history(session.into(), 10, None)?.is_empty() {
            return Err("unexpected reopened history".into());
        }
    }
    if reopened.history("missing".into(), 10, None).is_ok() {
        return Err("missing session unexpectedly exists after reopen".into());
    }
    for (session, limit) in [("", 10), ("self-check", 0), ("self-check", 1025), ("bad\nname", 10)] {
        if reopened.history(session.into(), limit, None).is_ok() {
            return Err("invalid history request accepted".into());
        }
    }
    reopened.stop()?;
    Ok(())
}

fn installed_product_acceptance(model: PathBuf) -> Result<String, String> {
    let mut index = 0u32;
    let dir = loop {
        let path = std::env::temp_dir().join(format!("drm-product-check-{}-{index}", std::process::id()));
        match std::fs::create_dir(&path) {
            Ok(()) => break path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                index = index.checked_add(1).ok_or("acceptance directories exhausted")?;
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    let result = (|| -> Result<String, String> {
        let database = dir.join("history.sqlite3");
        let host = Host::new()?;
        host.0.lock().map_err(|_| "core unavailable")?.activate_storage(database.clone())
            .map_err(|e| format!("{e:?}"))?;
        host.touch_session("product-acceptance")?;
        let records = local_inference::verify_installed_cpu(&host.0, &model)?;
        host.stop()?;
        drop(host);

        let reopened = Host::new()?;
        reopened.0.lock().map_err(|_| "core unavailable")?.activate_storage(database)
            .map_err(|e| format!("{e:?}"))?;
        let history = reopened.history("product-acceptance".into(), 10, None)?;
        if history.len() != records.len() { return Err("SQLite history count after restart mismatch".into()); }
        for (generation_id, text, state) in &records {
            if !history.iter().any(|entry| {
                &entry.generation_id == generation_id && entry.state.as_str() == state.as_str()
            }) {
                return Err("SQLite history state mismatch".into());
            }
            let request = OperationRequest {
                contract_version: CONTRACT_VERSION.into(),
                operation_id: "accept-read".into(),
                request: Command::ReadGeneration(drm_contracts::dto::ReadGenerationParams {
                    generation_id: generation_id.clone(),
                }),
            };
            let record = match reopened.0.lock().map_err(|_| "core unavailable")?
                .submit_process_generation(request).map_err(|e| format!("SQLite read: {e:?}"))? {
                CoreReply::Completed(CoreResult::HistoricalGeneration(record)) => record,
                _ => return Err("SQLite record missing after restart".into()),
            };
            if &record.text != text || record.prompt != "Once upon a time"
                || format!("{:?}", record.state).to_ascii_lowercase() != *state {
                return Err("SQLite durable content mismatch".into());
            }
        }
        reopened.stop()?;
        Ok(format!("PASS installed_cpu_gguf=1 streaming_fragments=1 stop_ack=1 sqlite_reopen=1 generations={} warm_model_reuse=1", records.len()))
    })();
    let cleanup = std::fs::remove_dir_all(dir).map_err(|e| e.to_string());
    match (result, cleanup) {
        (Ok(summary), Ok(())) => Ok(summary),
        (Err(error), _) => Err(error),
        (_, Err(error)) => Err(error),
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|arg| arg.to_str() == Some("--product-acceptance")) {
        if args.len() != 4 { std::process::exit(2); }
        let result = installed_product_acceptance(PathBuf::from(&args[2]));
        let report = match &result { Ok(value) => value.clone(), Err(error) => format!("FAIL {error}") };
        let saved = std::fs::write(&args[3], format!("{report}\\n")).is_ok();
        std::process::exit(if saved && result.is_ok() { 0 } else { 1 });
    }
    if args.get(1).and_then(|arg| arg.to_str()) == Some("--verify-build-tag") {
        let expected = args.get(2).and_then(|arg| arg.to_str());
        std::process::exit(if expected.is_some() && expected == portable_update::release_tag() { 0 } else { 1 });
    }
    if std::env::args().nth(1).as_deref() == Some("--self-check") {
        std::process::exit(if self_check().is_ok() { 0 } else { 1 });
    }
    let host = Host::new().expect("core initialization");
    tauri::Builder::default()
        .manage(host)
        .invoke_handler(tauri::generate_handler![save_text_file, list_preview_releases, read_status, read_hardware, list_sessions, create_session, read_history, read_generation, read_dialogue_page, cancel_generation, list_local_models, select_local_model, configure_local_inference, generate_local, check_portable_update, update_portable])
        .build(tauri::generate_context!())
        .expect("desktop initialization")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                let _ = app.state::<Host>().stop();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_name_rejects_traversal_and_allows_plain_names() {
        for bad in ["", "../x", "a/b", "a\\b", "..", "a..b", ".hidden", "a b.txt", "x".repeat(129).as_str()] {
            assert!(validate_export_name(bad).is_err(), "{bad:?}");
        }
        for good in ["theme.drmskin", "workspace.drmworkspace", "settings.drmconfig", "visual.drmsnapshot"] {
            assert!(validate_export_name(good).is_ok(), "{good:?}");
        }
    }
    #[test]
    fn gguf_discovery_is_read_only_and_ignores_symlinks() {
        let root = std::env::temp_dir().join(format!("drm-gguf-discovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("nested/deep/more")).unwrap();
        let mut fixture = b"GGUF".to_vec();
        fixture.extend(3u32.to_le_bytes());
        fixture.extend(1u64.to_le_bytes());
        fixture.extend(0u64.to_le_bytes());
        fixture.resize(128, 0);
        std::fs::write(root.join("nested/deep/more").join("sample.GGUF"), &fixture).unwrap();
        std::fs::write(root.join("mmproj-test.gguf"), &fixture).unwrap();
        std::fs::write(root.join("broken.gguf"), vec![0u8; 128]).unwrap();
        std::fs::write(root.join("other.txt"), vec![0u8; 128]).unwrap();
        let models = discover_model_files(root.to_string_lossy().to_string()).unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].name, "sample.GGUF");
        assert_eq!(models[0].size_bytes, "128");
        assert!(discover_model_files(root.join("other.txt").to_string_lossy().to_string()).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn ollama_manifest_discovery_uses_original_blob() {
        let root = std::env::temp_dir().join(format!("drm-ollama-discovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = root.join(".ollama/models");
        let manifests = store.join("manifests/registry.ollama.ai/library/demo");
        std::fs::create_dir_all(&manifests).unwrap();
        std::fs::create_dir_all(store.join("blobs")).unwrap();
        let digest = "a".repeat(64);
        let blob = store.join("blobs").join(format!("sha256-{digest}"));
        let mut fixture = b"GGUF".to_vec();
        fixture.extend(3u32.to_le_bytes());
        fixture.extend(1u64.to_le_bytes());
        fixture.extend(0u64.to_le_bytes());
        fixture.resize(128, 0);
        std::fs::write(&blob, fixture).unwrap();
        let manifest = serde_json::json!({"layers":[{"mediaType":"application/vnd.ollama.image.model","digest":format!("sha256:{digest}")}]});
        std::fs::write(manifests.join("latest"), manifest.to_string()).unwrap();
        let models = discover_model_files(root.to_string_lossy().to_string()).unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].path, blob.to_string_lossy().to_string());
        assert!(models[0].name.contains("demo/latest"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn actual_core_diagnostic_path() {
        self_check().unwrap();
    }
    #[test]
    fn diagnostic_history_rejects_invalid_cursors() {
        let host = Host::new().unwrap();
        let too_long = "a".repeat(129);
        for cursor in ["", "bad\nname", too_long.as_str()] {
            assert!(host.history("s".into(), 10, Some(cursor.into())).is_err());
        }
        host.stop().unwrap();
    }
    #[test]
    fn diagnostic_session_creation_rejects_invalid_identifiers() {
        let host = Host::new().unwrap();
        let too_long = "a".repeat(129);
        for session in ["", "bad\nname", too_long.as_str()] {
            assert!(host.touch_session(session).is_err());
        }
        host.stop().unwrap();
    }
    #[test]
    fn cancellation_without_owned_generation_is_denied() {
        let host = Host::new().unwrap();
        let error = host.cancel_generation(
            "session".into(), "generation".into(), "epoch".into(), "operation".into(),
        ).unwrap_err();
        assert!(error.contains("Denied"), "{error}");
        assert!(host.cancel_generation("".into(), "generation".into(),
            "epoch".into(), "operation".into()).is_err());
        host.stop().unwrap();
    }
    #[test]
    fn diagnostic_host_has_no_write_commands() {
        let host = Host::new().unwrap();
        assert!(host.query(Command::CreateSession(drm_contracts::dto::CreateSessionParams { session_id: "blocked".into() })).is_err());
        host.stop().unwrap();
    }
    #[test]
    fn read_domain_errors_have_distinct_codes_without_ownership_leaks() {
        for failure in [StorageError::Missing, StorageError::AccessDenied] {
            let error = core_read_error("read_generation", CoreError::StorageFailure(failure));
            assert_eq!(error.code, "storage.not_found");
            assert_eq!(error.category, "storage");
            assert_eq!(error.retry, RetryDisposition::Forbidden);
            assert_eq!(serde_json::to_value(&error).unwrap()["operationId"], "read_generation");
        }
        let database = core_read_error("read_history", CoreError::StorageFailure(StorageError::Database));
        assert_eq!(database.code, "storage.unavailable");
        assert_eq!(database.category, "storage");
        assert_eq!(database.retry, RetryDisposition::Manual);
        assert_eq!(database.operation_id, "read_history");
        let invalid = HostReadFailure::InvalidInput.structured("read_history");
        assert_eq!(invalid.code, "contract.invalid_params");
        assert_eq!(invalid.operation_id, "read_history");
        let storage_invalid = core_read_error("read_history", CoreError::StorageFailure(StorageError::InvalidInput));
        assert_eq!(storage_invalid.code, "contract.invalid_params");
    }

}
