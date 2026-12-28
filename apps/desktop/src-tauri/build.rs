fn main() {
    println!("cargo:rerun-if-env-changed=DRM_BUILD_RELEASE_TAG");
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&["save_text_file", "list_preview_releases", "read_status", "read_hardware", "list_sessions", "create_session", "read_history", "read_generation", "read_dialogue_page", "cancel_generation", "list_local_models", "select_local_model", "configure_local_inference", "generate_local", "read_performance", "check_portable_update", "update_portable", "start_model_download", "cancel_model_download", "read_obs_snapshot", "emit_obs_event"]),
        ),
    )
    .expect("desktop build metadata");
}
