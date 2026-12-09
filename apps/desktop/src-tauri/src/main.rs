#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use drm_composition::{Core, CoreReply, CoreResult};
use drm_contracts::{dto::{Command, OperationRequest}, CONTRACT_VERSION};
use drm_policy::{Action, Grant, Scope};
use drm_resources::Budget;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

const CALLER: &str = "desktop-diagnostics";

#[derive(Clone)]
struct Host(Arc<Mutex<Core>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    state: String,
    model_required: bool,
    inference_available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Gpu {
    name: String,
    dedicated_bytes: Option<String>,
    software: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hardware {
    cpu: Option<String>,
    logical_cpus: Option<usize>,
    ram_total_bytes: Option<String>,
    ram_available_bytes: Option<String>,
    gpus: Option<Vec<Gpu>>,
    os: Option<String>,
    architecture: String,
}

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
        Ok(Self(Arc::new(Mutex::new(core))))
    }

    fn query(&self, command: Command) -> Result<CoreResult, String> {
        let operation_id = match command {
            Command::GetStatus => "desktop-status",
            Command::HardwareSnapshot => "desktop-hardware",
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

    fn status(&self) -> Result<Status, String> {
        match self.query(Command::GetStatus)? {
            CoreResult::Status(value) => Ok(Status {
                state: format!("{:?}", value.state).to_ascii_lowercase(),
                model_required: value.model_required,
                inference_available: false,
            }),
            _ => Err("unexpected status response".into()),
        }
    }

    fn hardware(&self) -> Result<Hardware, String> {
        match self.query(Command::HardwareSnapshot)? {
            CoreResult::Hardware(value) => Ok(Hardware {
                cpu: value.cpu_brand,
                logical_cpus: value.logical_cpus,
                ram_total_bytes: value.ram_total_bytes.map(|n| n.to_string()),
                ram_available_bytes: value.ram_available_bytes.map(|n| n.to_string()),
                gpus: value.gpus.map(|adapters| adapters.into_iter().map(|gpu| Gpu {
                    name: gpu.name,
                    dedicated_bytes: gpu.dedicated_bytes.map(|n| n.to_string()),
                    software: gpu.software,
                }).collect()),
                os: value.os,
                architecture: value.architecture.into(),
            }),
            _ => Err("unexpected hardware response".into()),
        }
    }

    fn stop(&self) -> Result<(), String> {
        self.0.lock().map_err(|_| "core unavailable")?
            .shutdown().map_err(|e| format!("{e:?}"))
    }
}

#[tauri::command]
async fn read_status(state: State<'_, Host>) -> Result<Status, String> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.status())
        .await.map_err(|_| "diagnostic task failed".to_owned())?
}

#[tauri::command]
async fn read_hardware(state: State<'_, Host>) -> Result<Hardware, String> {
    let host = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.hardware())
        .await.map_err(|_| "diagnostic task failed".to_owned())?
}

fn self_check() -> Result<(), String> {
    let host = Host::new()?;
    let status = host.status()?;
    if status.state != "ready" || status.model_required || status.inference_available {
        return Err("unexpected bootstrap state".into());
    }
    host.hardware()?;
    host.stop()?;
    Ok(())
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--self-check") {
        std::process::exit(if self_check().is_ok() { 0 } else { 1 });
    }
    let host = Host::new().expect("core initialization");
    tauri::Builder::default()
        .manage(host)
        .invoke_handler(tauri::generate_handler![read_status, read_hardware])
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
    fn actual_core_diagnostic_path() {
        self_check().unwrap();
    }
    #[test]
    fn diagnostic_host_has_no_write_commands() {
        let host = Host::new().unwrap();
        assert!(host.query(Command::CreateSession(drm_contracts::dto::CreateSessionParams { session_id: "blocked".into() })).is_err());
        host.stop().unwrap();
    }
}
