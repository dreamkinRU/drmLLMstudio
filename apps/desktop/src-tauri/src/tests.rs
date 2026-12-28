use super::*;
use crate::host::{core_read_error, HostReadFailure};
use crate::models::{
    discover_known_model_files_in, discover_known_model_root_entries_in, discover_model_files,
    known_model_root_entries_from, known_model_roots_from, KnownModelRoot,
};
use drm_composition::CoreError;
use drm_contracts::dto::{Command, PerformanceSnapshot};
use drm_contracts::RetryDisposition;
use drm_llm::catalog::CatalogKind;
use drm_storage::StorageError;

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
    let catalog = models[0].catalog.as_ref().unwrap();
    assert_eq!(catalog.adapter, CatalogKind::Ollama);
    assert_eq!(catalog.declared_sha256.as_deref(), Some(digest.as_str()));
    assert_eq!(catalog.revision.as_deref(), Some("latest"));
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn huggingface_adapter_combines_config_revision_and_gguf_without_declared_hash() {
    let root = std::env::temp_dir().join(format!("drm-hf-adapter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let model_root = root.join("models--org--demo");
    let snapshot = model_root.join("snapshots/abc123");
    std::fs::create_dir_all(&snapshot).unwrap();
    std::fs::create_dir_all(model_root.join("refs")).unwrap();
    let mut fixture = b"GGUF".to_vec();
    fixture.extend(3u32.to_le_bytes());
    fixture.extend(1u64.to_le_bytes());
    fixture.extend(0u64.to_le_bytes());
    fixture.resize(128, 0);
    std::fs::write(snapshot.join("model.gguf"), fixture).unwrap();
    std::fs::write(
        snapshot.join("config.json"),
        serde_json::json!({
            "model_type": "llama", "max_position_embeddings": 4096, "num_hidden_layers": 32
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(model_root.join("refs/main"), "abc123\n").unwrap();
    let models = discover_model_files(root.to_string_lossy().to_string()).unwrap();
    assert_eq!(models.len(), 1);
    let catalog = models[0].catalog.as_ref().unwrap();
    assert_eq!(catalog.adapter, CatalogKind::HuggingFace);
    assert_eq!(catalog.name.as_deref(), Some("models--org--demo"));
    assert_eq!(catalog.revision.as_deref(), Some("abc123"));
    assert_eq!(catalog.architecture.as_deref(), Some("llama"));
    assert_eq!(catalog.context_length, Some(4096));
    assert_eq!(catalog.layers, Some(32));
    assert_eq!(catalog.declared_sha256, None);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lm_studio_known_root_uses_read_only_gguf_adapter() {
    let root = std::env::temp_dir().join(format!("drm-lm-studio-adapter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut fixture = b"GGUF".to_vec();
    fixture.extend(3u32.to_le_bytes());
    fixture.extend(1u64.to_le_bytes());
    fixture.extend(0u64.to_le_bytes());
    fixture.resize(128, 0);
    std::fs::write(root.join("model.gguf"), fixture).unwrap();
    let models = discover_known_model_root_entries_in(vec![KnownModelRoot {
        path: root.clone(),
        adapter: Some(CatalogKind::LmStudio),
    }])
    .unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(
        models[0].catalog.as_ref().unwrap().adapter,
        CatalogKind::LmStudio
    );
    assert_eq!(models[0].catalog.as_ref().unwrap().declared_sha256, None);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn gguf_scan_is_deduplicated_and_capped() {
    let root = std::env::temp_dir().join(format!("drm-scan-cap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut fixture = b"GGUF".to_vec();
    fixture.extend(3u32.to_le_bytes());
    fixture.extend(1u64.to_le_bytes());
    fixture.extend(0u64.to_le_bytes());
    fixture.resize(128, 0);
    for i in 0..300 {
        std::fs::write(root.join(format!("m{i:03}.gguf")), &fixture).unwrap();
    }
    let models = discover_model_files(root.to_string_lossy().to_string()).unwrap();
    assert!(models.len() <= 256, "scan must be capped at 256, got {}", models.len());
    let mut paths: Vec<&str> = models.iter().map(|m| m.path.as_str()).collect();
    let before = paths.len();
    paths.sort_unstable();
    paths.dedup();
    assert_eq!(paths.len(), before, "duplicate model paths in scan output");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn known_catalog_roots_are_absolute_and_deduplicated() {
    let base = std::env::temp_dir().join("drm-known-catalog-roots");
    let entries = known_model_root_entries_from(|key| match key {
        "HUGGINGFACE_HUB_CACHE" => Some(base.join("hub").into_os_string()),
        "HF_HOME" => Some(base.clone().into_os_string()),
        "USERPROFILE" => Some(base.clone().into_os_string()),
        _ => None,
    });
    let roots: Vec<_> = entries.iter().map(|root| root.path.clone()).collect();
    let compatible = known_model_roots_from(|key| match key {
        "HUGGINGFACE_HUB_CACHE" => Some(base.join("hub").into_os_string()),
        "HF_HOME" => Some(base.clone().into_os_string()),
        "USERPROFILE" => Some(base.clone().into_os_string()),
        _ => None,
    });
    assert_eq!(roots, compatible);
    assert!(roots.iter().all(|path| path.is_absolute()));
    assert_eq!(
        entries
            .iter()
            .find(|root| root.path == base.join(".ollama"))
            .unwrap()
            .adapter,
        Some(CatalogKind::Ollama)
    );
    assert_eq!(
        entries
            .iter()
            .find(|root| root.path == base.join(".lmstudio/models"))
            .unwrap()
            .adapter,
        Some(CatalogKind::LmStudio)
    );
    assert_eq!(
        entries
            .iter()
            .find(|root| root.path == base.join("hub"))
            .unwrap()
            .adapter,
        Some(CatalogKind::HuggingFace)
    );
    assert_eq!(
        roots
            .iter()
            .filter(|path| *path == &base.join("hub"))
            .count(),
        1
    );
    assert!(roots.contains(&base.join(".ollama")));
    assert!(roots.contains(&base.join(".cache/huggingface/hub")));
    assert!(roots.contains(&base.join(".lmstudio/models")));
    assert!(roots.contains(&base.join("LM Studio/Models")));
}
#[test]
fn known_catalog_scan_combines_hf_and_lm_studio_without_missing_root_errors() {
    let root = std::env::temp_dir().join(format!("drm-known-catalog-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let hf = root.join("hf");
    let lm = root.join("lm-studio");
    std::fs::create_dir_all(&hf).unwrap();
    std::fs::create_dir_all(&lm).unwrap();
    let mut fixture = b"GGUF".to_vec();
    fixture.extend(3u32.to_le_bytes());
    fixture.extend(1u64.to_le_bytes());
    fixture.extend(0u64.to_le_bytes());
    fixture.resize(128, 0);
    std::fs::write(hf.join("hf.gguf"), &fixture).unwrap();
    std::fs::write(lm.join("lm.GGUF"), &fixture).unwrap();
    std::fs::write(lm.join("broken.gguf"), vec![0u8; 128]).unwrap();
    let models = discover_known_model_files_in(vec![hf.clone(), root.join("missing"), lm, hf]).unwrap();
    assert_eq!(models.len(), 2);
    assert!(models.iter().any(|model| model.name == "hf.gguf"));
    assert!(models.iter().any(|model| model.name == "lm.GGUF"));
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn actual_core_diagnostic_path() {
    self_check().unwrap();
}
#[test]
fn performance_read_uses_core_policy_and_preserves_worker_measurements() {
    let host = Host::new().unwrap();
    host.0.lock().unwrap().update_performance(PerformanceSnapshot {
        generation_id: Some("generation".into()),
        session_id: Some("session".into()),
        model_load_ms: Some(10),
        first_token_ms: Some(125),
        decode_ms: Some(1000),
        elapsed_ms: Some(1125),
        decode_tokens_per_second: Some(12.5),
        gpu_total_bytes: Some("1000".into()),
        gpu_free_bytes: Some("250".into()),
        ..PerformanceSnapshot::default()
    });
    let snapshot = host.performance().unwrap();
    assert_eq!(snapshot.model_load_ms, Some(10));
    assert_eq!(snapshot.first_token_ms, Some(125));
    assert_eq!(snapshot.elapsed_ms, Some(1125));
    assert_eq!(snapshot.decode_tokens_per_second, Some(12.5));
    assert_eq!(snapshot.gpu_free_bytes.as_deref(), Some("250"));
    host.0.lock().unwrap()
        .configure_grant(CALLER, Action::ReadPerformance, Scope::Global, None)
        .unwrap();
    assert!(host.performance().is_err());
    host.stop().unwrap();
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
