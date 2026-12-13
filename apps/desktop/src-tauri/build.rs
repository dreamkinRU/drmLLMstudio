fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&["read_status", "read_hardware", "list_sessions", "create_session", "read_history", "read_generation", "read_dialogue_page", "cancel_generation"]),
        ),
    )
    .expect("desktop build metadata");
}
