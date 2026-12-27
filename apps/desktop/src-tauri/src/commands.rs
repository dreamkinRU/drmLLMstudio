use crate::host::{core_read_error, host_read_error, host_unavailable, Host};
use crate::{local_inference, portable_update};
use crate::models::{discover_model_files, ModelCandidate};
use drm_composition::{history_record_dto, CoreReply, CoreResult};
use drm_contracts::{
    dto::{
        CancelGenerationResult, Command, HardwarePassport, HistoryEntry, HistoryPage, HistoryRecord,
        OperationRequest, PerformanceSnapshot, StatusResult, StructuredError,
    },
    RetryDisposition, CONTRACT_VERSION,
};
use std::sync::Arc;
use tauri::{Manager, State};

#[tauri::command]
pub(crate) async fn read_status(state: State<'_, Host>, app: tauri::AppHandle) -> Result<StatusResult, StructuredError> {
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
pub(crate) async fn read_hardware(state: State<'_, Host>) -> Result<HardwarePassport, StructuredError> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.hardware().map_err(|_| host_unavailable("read_hardware")))
        .await.map_err(|_| host_unavailable("read_hardware"))?
}

#[tauri::command]
pub(crate) async fn read_performance(state: State<'_, Host>) -> Result<PerformanceSnapshot, StructuredError> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.performance().map_err(|_| host_unavailable("read_performance")))
        .await.map_err(|_| host_unavailable("read_performance"))?
}

#[tauri::command]
pub(crate) async fn create_session(state: State<'_, Host>, session_id: String) -> Result<String, String> {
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
pub(crate) async fn list_sessions(state: State<'_, Host>) -> Result<Vec<String>, String> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.sessions())
        .await.map_err(|_| "diagnostic task failed".to_owned())?
}

/// Exact set of user-owned persisted generation IDs; no untrusted model access.
#[tauri::command]
pub(crate) async fn read_dialogue_page(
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
        let ids: Vec<String> = history.into_iter().take(20).map(|e| e.generation_id).collect();
        let mut entries = Vec::with_capacity(ids.len());
        if !ids.is_empty() {
            // Batch read all page records in a single storage round-trip
            // instead of up to 20 individual submit_process_generation calls.
            let mut core = host.0.lock().map_err(|_| host_unavailable("read_dialogue_page"))?;
            let records = core.submit_process_generations_batch(ids)
                .map_err(|e| core_read_error("read_dialogue_page", e))?;
            for record in records {
                if record.session_id != session_id {
                    return Err(host_read_error("read_dialogue_page", "storage.not_found",
                        "storage", RetryDisposition::Forbidden, "The requested local record was not found."));
                }
                entries.push(history_record_dto(&record));
            }
        }
        Ok(HistoryPage { entries, next_cursor })
    }).await.map_err(|_| host_unavailable("read_dialogue_page"))?
}

#[tauri::command]
pub(crate) async fn read_generation(state: State<'_, Host>, generation_id: String) -> Result<HistoryRecord, StructuredError> {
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
pub(crate) async fn read_history(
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
pub(crate) async fn cancel_generation(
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

#[tauri::command]
pub(crate) async fn list_local_models(directory: String) -> Result<Vec<ModelCandidate>, String> {
    tauri::async_runtime::spawn_blocking(move || discover_model_files(directory))
        .await.map_err(|e| format!("Поиск GGUF: {e}"))?
}

/// User-selected local file: this is explicitly a Product First CPU mode,
/// NOT an approved protected AppContainer release.
#[tauri::command]
pub(crate) async fn select_local_model(
    state: State<'_, Host>, path: String,
) -> Result<local_inference::ModelInfo, String> {
    let runtime = Arc::clone(&state.1);
    tauri::async_runtime::spawn_blocking(move || runtime.select_model(path))
        .await.map_err(|_| "model selection task failed".to_owned())?
}

#[tauri::command]
pub(crate) async fn configure_local_inference(
    state: State<'_, Host>,
    settings: local_inference::InferenceSettings,
) -> Result<local_inference::InferenceSettings, String> {
    state.1.configure(settings)
}

#[tauri::command]
pub(crate) async fn generate_local(
    state: State<'_, Host>, app: tauri::AppHandle,
    session_id: String, prompt: String,
) -> Result<local_inference::StartedGeneration, String> {
    let runtime = Arc::clone(&state.1);
    let core = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || runtime.start(core, app, session_id, prompt))
        .await.map_err(|_| "local inference task failed".to_owned())?
}

#[tauri::command]
pub(crate) async fn list_preview_releases(app: tauri::AppHandle) -> Result<Vec<portable_update::PreviewInfo>, String> {
    portable_update::list_previews(&app)
}

#[tauri::command]
pub(crate) async fn check_portable_update(app: tauri::AppHandle, tag: Option<String>) -> Result<portable_update::UpdateResult, String> {
    tauri::async_runtime::spawn_blocking(move || portable_update::check(&app, tag))
        .await.map_err(|_| "Update check task failed".to_owned())?
}

#[tauri::command]
pub(crate) async fn update_portable(state: State<'_, Host>, app: tauri::AppHandle, tag: Option<String>) -> Result<portable_update::UpdateResult, String> {
    let runtime = Arc::clone(&state.1);
    runtime.begin_update()?;
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || portable_update::update(&handle, tag))
        .await.map_err(|_| "Portable update task failed".to_owned()).and_then(|r| r);
    if result.as_ref().is_ok_and(|r| r.status == "staged") {
        // The helper waits for the process to exit before touching either EXE.
        // Tauri's Exit handler shuts down the resident worker and Core.
        app.exit(0);
        // If the exit never completes (hung shutdown handler), do not leave
        // admission closed forever: re-open it after a grace period so model
        // selection keeps working in the still-running process.
        let watchdog = Arc::clone(&runtime);
        tauri::async_runtime::spawn(async move {
            tauri::async_runtime::sleep(std::time::Duration::from_secs(15)).await;
            watchdog.recover();
        });
    } else {
        runtime.end_update();
    }
    result
}

pub(crate) fn validate_export_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 128 || name.starts_with('.') || name.contains('/') || name.contains('\\')
        || name.contains("..") || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err("Недопустимое имя файла".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn save_text_file(app: tauri::AppHandle, name: String, content: String) -> Result<String, String> {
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
