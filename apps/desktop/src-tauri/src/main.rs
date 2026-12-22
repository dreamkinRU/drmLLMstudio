#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use commands::*;
use diagnostics::{installed_product_acceptance, self_check};
use host::Host;
use std::path::PathBuf;
use tauri::Manager;

mod commands;
mod diagnostics;
mod host;
mod local_inference;
mod models;
mod resident_worker;
mod portable_update;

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
mod tests;
