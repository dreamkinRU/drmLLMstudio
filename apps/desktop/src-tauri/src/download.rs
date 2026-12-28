use drm_llm::download::{DownloadManager, DownloadRequest};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

#[derive(Default, Clone)]
pub(crate) struct DownloadJobs {
    jobs: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

pub(crate) fn parse_sha256_hex(value: &str) -> Result<[u8; 32], String> {
    let value = value.trim().to_ascii_lowercase();
    if value.len() != 64 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("expected_sha256 must be 64 hex chars".into());
    }
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

fn job_id() -> String {
    format!(
        "dl-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    )
}

#[tauri::command]
pub(crate) fn start_model_download(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, DownloadJobs>,
    url: String,
    file_name: String,
    expected_size: u64,
    expected_sha256: String,
) -> Result<String, String> {
    if url.is_empty() || !url.starts_with("https://") {
        return Err("only https:// download sources are accepted".into());
    }
    if file_name.is_empty()
        || file_name.contains(['/', '\\'])
        || file_name.contains("..")
        || file_name.len() > 128
    {
        return Err("invalid file_name".into());
    }
    if expected_size == 0 || expected_size > 512 * 1024 * 1024 * 1024 {
        return Err("expected_size out of range".into());
    }
    let sha256 = parse_sha256_hex(&expected_sha256)?;
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("models");
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;

    let id = job_id();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut map = jobs.jobs.lock().map_err(|e| e.to_string())?;
        if map.len() >= 4 {
            return Err("too many concurrent downloads".into());
        }
        map.insert(id.clone(), cancel.clone());
    }

    let manager = DownloadManager::new().map_err(|e| e.to_string())?;
    let request = DownloadRequest {
        url,
        directory,
        file_name,
        expected_size,
        expected_sha256: sha256,
    };
    let emit_app = app.clone();
    let jobs_state = jobs.inner().clone();
    let returned_id = id.clone();
    std::thread::spawn(move || {
        let _ = emit_app.emit("model-download-started", &id);
        let result = manager.download(&request, &cancel);
        let _ = jobs_state.remove(&id);
        match result {
            Ok(receipt) => {
                let _ = emit_app.emit(
                    "model-download-finished",
                    serde_json::json!({
                        "id": id,
                        "path": receipt.path,
                        "size": receipt.size,
                        "sha256": hex(&receipt.sha256),
                        "resumed": receipt.resumed,
                    }),
                );
            }
            Err(error) => {
                let _ = emit_app.emit(
                    "model-download-failed",
                    serde_json::json!({ "id": id, "error": error.to_string() }),
                );
            }
        }
    });
    Ok(returned_id)
}

#[tauri::command]
pub(crate) fn cancel_model_download(
    jobs: tauri::State<'_, DownloadJobs>,
    id: String,
) -> Result<(), String> {
    let map = jobs.jobs.lock().map_err(|e| e.to_string())?;
    match map.get(&id) {
        Some(flag) => {
            flag.store(true, Ordering::Release);
            Ok(())
        }
        None => Err("unknown download id".into()),
    }
}

fn hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl DownloadJobs {
    fn remove(&self, id: &str) -> bool {
        self.jobs
            .lock()
            .map(|mut m| m.remove(id).is_some())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_roundtrip() {
        let hex = "cf6e0f2be3cf6ce8a35746e51688f4b6e4e78e1c3e9b0492de37d0f4cce1bf44";
        let parsed = parse_sha256_hex(hex).unwrap();
        assert_eq!(parsed[0], 0xcf);
        assert_eq!(parsed[31], 0x44);
        assert!(parse_sha256_hex("xyz").is_err());
        assert!(parse_sha256_hex(&"ab".repeat(33)).is_err());
    }

    #[test]
    fn cancel_flag_stops_unknown_id() {
        let jobs = DownloadJobs::default();
        {
            let mut map = jobs.jobs.lock().unwrap();
            map.insert("a".to_string(), Arc::new(AtomicBool::new(false)));
        }
        let flag = jobs.jobs.lock().unwrap().get("a").unwrap().clone();
        flag.store(true, Ordering::Release);
        assert!(flag.load(Ordering::Acquire));
        assert!(jobs.remove("missing") == false);
    }
}
