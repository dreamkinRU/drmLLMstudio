use drm_llm::catalog::{
    inspect_gguf_path, parse_huggingface_config, parse_ollama_manifest, read_metadata_file,
    CatalogError, CatalogKind, CatalogMetadata,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(1);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "drm-catalog-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn key(bytes: &mut Vec<u8>, name: &str, kind: u32) {
    bytes.extend((name.len() as u64).to_le_bytes());
    bytes.extend(name.as_bytes());
    bytes.extend(kind.to_le_bytes());
}

fn string_entry(bytes: &mut Vec<u8>, name: &str, value: &str) {
    key(bytes, name, 8);
    bytes.extend((value.len() as u64).to_le_bytes());
    bytes.extend(value.as_bytes());
}

fn u32_entry(bytes: &mut Vec<u8>, name: &str, value: u32) {
    key(bytes, name, 4);
    bytes.extend(value.to_le_bytes());
}

fn u64_entry(bytes: &mut Vec<u8>, name: &str, value: u64) {
    key(bytes, name, 10);
    bytes.extend(value.to_le_bytes());
}

fn gguf() -> Vec<u8> {
    let mut bytes = b"GGUF".to_vec();
    bytes.extend(3u32.to_le_bytes());
    bytes.extend(0u64.to_le_bytes());
    bytes.extend(6u64.to_le_bytes());
    string_entry(&mut bytes, "general.architecture", "qwen3");
    string_entry(&mut bytes, "general.name", "fixture-model");
    u32_entry(&mut bytes, "qwen3.block_count", 32);
    u32_entry(&mut bytes, "qwen3.context_length", 32768);
    u64_entry(&mut bytes, "general.parameter_count", 8_000_000_000);
    u32_entry(&mut bytes, "general.file_type", 7);
    bytes
}

#[test]
fn ollama_manifest_exposes_only_declared_identity() {
    let digest = "A".repeat(64);
    let raw = serde_json::json!({"layers": [{
        "mediaType": "application/vnd.ollama.image.model",
        "digest": format!("sha256:{digest}"),
        "size": 123456789
    }]});
    let metadata = parse_ollama_manifest(&serde_json::to_vec(&raw).unwrap()).unwrap();
    assert_eq!(metadata.adapter, CatalogKind::Ollama);
    assert_eq!(
        metadata.declared_sha256.as_deref(),
        Some("a".repeat(64).as_str())
    );
    assert_eq!(metadata.declared_size_bytes.as_deref(), Some("123456789"));
    assert_eq!(metadata.architecture, None);

    for invalid in [
        serde_json::json!({"layers": []}),
        serde_json::json!({"layers": [{"mediaType": "application/vnd.ollama.image.model", "digest": "sha256:bad"}]}),
        serde_json::json!({"layers": [{"mediaType": "application/vnd.ollama.image.config", "digest": format!("sha256:{digest}")}]}),
    ] {
        assert_eq!(
            parse_ollama_manifest(&serde_json::to_vec(&invalid).unwrap()),
            Err(CatalogError::InvalidMetadata)
        );
    }
    assert_eq!(
        parse_ollama_manifest(&vec![0; 1024 * 1024 + 1]),
        Err(CatalogError::TooLarge)
    );
}

#[test]
fn huggingface_config_keeps_supported_fields_and_unknowns() {
    let raw = serde_json::json!({
        "architectures": ["Qwen3ForCausalLM"],
        "max_position_embeddings": 32768,
        "num_hidden_layers": 32,
        "quantization_config": {"quant_method": "gptq"}
    });
    let metadata = parse_huggingface_config(&serde_json::to_vec(&raw).unwrap()).unwrap();
    assert_eq!(metadata.adapter, CatalogKind::HuggingFace);
    assert_eq!(metadata.architecture.as_deref(), Some("Qwen3ForCausalLM"));
    assert_eq!(metadata.context_length, Some(32768));
    assert_eq!(metadata.layers, Some(32));
    assert_eq!(metadata.quantization.as_deref(), Some("gptq"));
    assert_eq!(metadata.declared_sha256, None);
    assert_eq!(metadata.parameter_count, None);

    let unknown = parse_huggingface_config(br#"{"model_type":""}"#).unwrap();
    assert_eq!(unknown.architecture, None);
    assert_eq!(unknown.context_length, None);
    assert_eq!(
        parse_huggingface_config(b"not json"),
        Err(CatalogError::InvalidMetadata)
    );
}

#[test]
fn gguf_adapter_reads_bounded_metadata_without_hashing_or_mutating() {
    let fixture = Fixture::new();
    let path = fixture.path().join("model.gguf");
    let raw = gguf();
    std::fs::write(&path, &raw).unwrap();
    let metadata = inspect_gguf_path(&path, CatalogKind::LmStudio).unwrap();
    assert_eq!(metadata.adapter, CatalogKind::LmStudio);
    assert_eq!(metadata.name.as_deref(), Some("fixture-model"));
    assert_eq!(metadata.architecture.as_deref(), Some("qwen3"));
    assert_eq!(metadata.context_length, Some(32768));
    assert_eq!(metadata.layers, Some(32));
    assert_eq!(metadata.parameter_count.as_deref(), Some("8000000000"));
    assert_eq!(metadata.file_type, Some(7));
    assert_eq!(metadata.declared_sha256, None);
    assert_eq!(std::fs::read(&path).unwrap(), raw);
}

#[test]
fn metadata_reads_reject_symlinks_and_oversized_files() {
    let fixture = Fixture::new();
    let target = fixture.path().join("config.json");
    std::fs::write(&target, b"{}").unwrap();
    let large = fixture.path().join("large.json");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(1024 * 1024 + 1)
        .unwrap();
    assert_eq!(read_metadata_file(&large), Err(CatalogError::TooLarge));

    #[cfg(unix)]
    {
        let link = fixture.path().join("link.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert_eq!(read_metadata_file(&link), Err(CatalogError::Unsupported));
        assert_eq!(
            inspect_gguf_path(&link, CatalogKind::HuggingFace),
            Err(CatalogError::Unsupported)
        );
    }
}

#[test]
fn merge_missing_preserves_declared_identity_and_fills_only_unknown_fields() {
    let mut declared = CatalogMetadata::new(CatalogKind::Ollama);
    declared.declared_sha256 = Some("a".repeat(64));
    declared.architecture = Some("manifest-architecture".into());
    let mut gguf = CatalogMetadata::new(CatalogKind::Ollama);
    gguf.architecture = Some("gguf-architecture".into());
    gguf.context_length = Some(4096);
    gguf.declared_sha256 = Some("b".repeat(64));
    declared.merge_missing(gguf);
    assert_eq!(
        declared.architecture.as_deref(),
        Some("manifest-architecture")
    );
    assert_eq!(declared.context_length, Some(4096));
    assert_eq!(
        declared.declared_sha256.as_deref(),
        Some("a".repeat(64).as_str())
    );
}
