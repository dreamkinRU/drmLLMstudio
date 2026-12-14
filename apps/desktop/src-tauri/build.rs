fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&["read_status", "read_hardware", "list_sessions", "create_session", "read_history", "read_generation", "read_dialogue_page", "cancel_generation", "select_local_model", "configure_local_inference", "generate_local"]),
        ),
    )
    .expect("desktop build metadata");
}
