#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use commands::*;
use download::{cancel_model_download, start_model_download};
use obs::{emit_obs_event, read_obs_snapshot};
use diagnostics::{installed_product_acceptance, self_check};
use drm_composition::{Core, CoreResult};
use drm_contracts::dto::{Command, StatusResult};
use drm_policy::{Action, Grant, Scope};
use drm_resources::Budget;
use host::Host;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::Manager;

mod commands;
#[cfg(debug_assertions)]
mod dev_window;
mod download;
mod diagnostics;
mod host;
mod local_inference;
mod models;
mod obs;
mod monitor;
mod performance;
mod resident_worker;
mod portable_update;

const CALLER: &str = "desktop-diagnostics";

#[cfg(debug_assertions)]
const DEV_IPC_PERMISSIONS: &[&str] = &[
    "allow-read-status",
    "allow-read-hardware",
    "allow-list-sessions",
    "allow-create-session",
    "allow-read-history",
    "allow-read-generation",
    "allow-read-dialogue-page",
    "allow-cancel-generation",
    "allow-list-local-models",
    "allow-select-local-model",
    "allow-configure-local-inference",
    "allow-generate-local",
    "allow-read-performance",
    "allow-read-obs-snapshot",
    "allow-emit-obs-event",
    "core:window:allow-close",
    "core:window:allow-minimize",
    "core:window:allow-toggle-maximize",
    "core:window:allow-start-dragging",
    "core:event:allow-listen",
    "core:event:allow-unlisten",
];

impl Host {
    pub(crate) fn new() -> Result<Self, String> {
        // Deny resource admission until the later measured planner is available.
        let mut core = Core::new(Budget { ram_bytes: 0, vram_bytes: BTreeMap::new() })
            .map_err(|e| format!("{e:?}"))?;
        core.start().map_err(|e| format!("{e:?}"))?;
        for action in [Action::ReadStatus, Action::ReadHardware, Action::ReadPerformance] {
            core.configure_grant(CALLER, action, Scope::Global, Some(Grant::Allow))
                .map_err(|e| format!("{e:?}"))?;
        }
        Ok(Self(Arc::new(Mutex::new(core)), Arc::new(local_inference::LocalInference::default())))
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

    pub(crate) fn status(&self) -> Result<StatusResult, String> {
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
    #[cfg(debug_assertions)]
    let dev_options = match dev_window::from_args(&args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("DEV arguments: {error}");
            std::process::exit(2);
        }
    };
    #[cfg(debug_assertions)]
    let dev_isolation = if let Some(options) = dev_options.as_ref() {
        match options.isolate() {
            Ok(isolation) => Some(isolation),
            Err(error) => {
                eprintln!("DEV isolation: {error}");
                std::process::exit(2);
            }
        }
    } else {
        None
    };
    #[cfg(not(debug_assertions))]
    let dev_options: Option<String> = None;
    #[cfg(not(debug_assertions))]
    if args.iter().any(|arg| {
        let value = arg.to_string_lossy();
        value.starts_with("--dev-url") || value.starts_with("--dev-session")
    }) {
        eprintln!("DEV arguments require a debug build");
        std::process::exit(2);
    }
    let native_dev = dev_options.is_some();
    let host = Host::new().expect("core initialization");
    let mut monitor = if native_dev { None } else { Some(monitor::start(host.clone()).expect("monitor channel")) };
    if let Some(m) = monitor.as_ref() {
        eprintln!(
            "loopback monitor: http://{} (the served page carries the session token)",
            m.addr()
        );
    }
    let builder = tauri::Builder::default()
        .manage(host)
        .manage(download::DownloadJobs::default())
        .manage(std::sync::Arc::new(obs::ObsState::default()))
        .setup(move |app| {
            #[cfg(debug_assertions)]
            if let (Some(options), Some(isolation)) = (dev_options.as_ref(), dev_isolation.as_ref()) {
                let current = options.isolate().map_err(|error| format!("DEV isolation: {error}"))?;
                if &current != isolation {
                    return Err("DEV isolation changed during startup".into());
                }
                let mut capability = tauri::ipc::CapabilityBuilder::new("dev-loopback")
                    .local(false)
                    .window("main")
                    .remote(options.ipc_origin().map_err(|error| format!("DEV origin: {error}"))?);
                for permission in DEV_IPC_PERMISSIONS {
                    capability = capability.permission(*permission);
                }
                app.add_capability(capability).map_err(|error| error.to_string())?;
                let mut config = app.config().app.windows.first().cloned().ok_or("DEV window config is missing")?;
                config.url = tauri::WebviewUrl::External(options.url.parse().map_err(|_| "Invalid DEV URL".to_string())?);
                let window = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)
                    .map_err(|error| error.to_string())?
                    .data_directory(isolation.webview.clone())
                    .build()
                    .map_err(|error| error.to_string())?;
                window.set_title("drmLLMstudio — DEV").map_err(|error| error.to_string())?;
            }
            #[cfg(not(debug_assertions))]
            let _ = &dev_options;
            Ok(())
        });
    let builder = if native_dev {
        builder.invoke_handler(tauri::generate_handler![read_status, read_hardware, list_sessions, create_session, read_history, read_generation, read_dialogue_page, cancel_generation, list_local_models, select_local_model, configure_local_inference, generate_local, read_performance, read_obs_snapshot, emit_obs_event])
    } else {
        builder.invoke_handler(tauri::generate_handler![save_text_file, list_preview_releases, read_status, read_hardware, list_sessions, create_session, read_history, read_generation, read_dialogue_page, cancel_generation, list_local_models, select_local_model, configure_local_inference, generate_local, read_performance, check_portable_update, update_portable, start_model_download, cancel_model_download, read_obs_snapshot, emit_obs_event])
    };
    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    #[cfg(debug_assertions)]
    if native_dev {
        let windows = &mut context.config_mut().app.windows;
        if windows.len() != 1 {
            eprintln!("DEV requires exactly one main window config");
            std::process::exit(2);
        }
        windows[0].create = false;
    }
    builder
        .build(context)
        .expect("desktop initialization")
        .run(move |app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Some(m) = monitor.take() {
                    m.shutdown();
                }
                let _ = app.state::<Host>().stop();
            }
        });
}

#[cfg(test)]
mod tests;
