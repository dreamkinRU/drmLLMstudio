use crate::local_inference;
use drm_llm::catalog::{
    inspect_gguf_path, parse_ollama_manifest, read_huggingface_config, read_metadata_file,
    CatalogKind, CatalogMetadata,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelCandidate {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) size_bytes: String,
    pub(crate) catalog: Option<CatalogMetadata>,
}

#[derive(Clone)]
pub(crate) struct KnownModelRoot {
    pub(crate) path: PathBuf,
    pub(crate) adapter: Option<CatalogKind>,
}

fn push_known_root(roots: &mut Vec<KnownModelRoot>, path: PathBuf, adapter: Option<CatalogKind>) {
    if !path.is_absolute() || roots.len() >= 16 {
        return;
    }
    if let Some(existing) = roots.iter_mut().find(|root| root.path == path) {
        if existing.adapter.is_none() {
            existing.adapter = adapter;
        }
        return;
    }
    roots.push(KnownModelRoot { path, adapter });
}

pub(crate) fn known_model_root_entries_from(
    mut get: impl FnMut(&str) -> Option<std::ffi::OsString>,
) -> Vec<KnownModelRoot> {
    let mut roots = Vec::new();
    for (key, adapter) in [
        ("OLLAMA_MODELS", Some(CatalogKind::Ollama)),
        ("HF_HUB_CACHE", Some(CatalogKind::HuggingFace)),
        ("HUGGINGFACE_HUB_CACHE", Some(CatalogKind::HuggingFace)),
    ] {
        if let Some(path) = get(key) {
            push_known_root(&mut roots, PathBuf::from(path), adapter);
        }
    }
    if let Some(path) = get("HF_HOME") {
        push_known_root(
            &mut roots,
            PathBuf::from(path).join("hub"),
            Some(CatalogKind::HuggingFace),
        );
    }
    if let Some(path) = get("XDG_CACHE_HOME") {
        push_known_root(
            &mut roots,
            PathBuf::from(path).join("huggingface/hub"),
            Some(CatalogKind::HuggingFace),
        );
    }
    if let Some(home) = get("USERPROFILE").or_else(|| get("HOME")) {
        let home = PathBuf::from(home);
        for (suffix, adapter) in [
            (".ollama", Some(CatalogKind::Ollama)),
            (".cache/huggingface/hub", Some(CatalogKind::HuggingFace)),
            (".lmstudio/models", Some(CatalogKind::LmStudio)),
            ("LM Studio/Models", Some(CatalogKind::LmStudio)),
        ] {
            push_known_root(&mut roots, home.join(suffix), adapter);
        }
    }
    roots
}

#[cfg(test)]
pub(crate) fn known_model_roots_from(
    get: impl FnMut(&str) -> Option<std::ffi::OsString>,
) -> Vec<PathBuf> {
    known_model_root_entries_from(get)
        .into_iter()
        .map(|root| root.path)
        .collect()
}

fn known_model_roots() -> Vec<KnownModelRoot> {
    known_model_root_entries_from(|key| std::env::var_os(key))
}

fn valid_metadata_text(value: &str, limit: usize) -> Option<String> {
    let value = value.trim();
    (!value.is_empty() && value.len() <= limit && !value.chars().any(char::is_control))
        .then(|| value.to_owned())
}

fn enrich_gguf(candidate: &mut ModelCandidate, adapter: CatalogKind) {
    let mut metadata = candidate
        .catalog
        .take()
        .unwrap_or_else(|| CatalogMetadata::new(adapter));
    if let Ok(gguf) = inspect_gguf_path(Path::new(&candidate.path), adapter) {
        metadata.merge_missing(gguf);
    }
    candidate.catalog = Some(metadata);
}

fn huggingface_config(root: &Path, candidate: &Path) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let mut directory = candidate.parent()?;
    for _ in 0..8 {
        if !directory.starts_with(root) {
            return None;
        }
        let config = directory.join("config.json");
        if std::fs::symlink_metadata(&config).is_ok_and(|metadata| metadata.file_type().is_file()) {
            let snapshot = directory
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name == "snapshots");
            let model_root = if snapshot {
                directory.parent()?.parent()?.to_path_buf()
            } else {
                directory.to_path_buf()
            };
            return Some((config, model_root, directory.to_path_buf()));
        }
        if directory == root {
            break;
        }
        directory = directory.parent()?;
    }
    None
}

fn huggingface_revision(model_root: &Path, config_directory: &Path) -> Option<String> {
    if let Ok(raw) = read_metadata_file(&model_root.join("refs/main")) {
        if let Ok(revision) = std::str::from_utf8(&raw) {
            let revision = revision.trim();
            if revision.len() <= 128 && revision.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Some(revision.to_owned());
            }
        }
    }
    let snapshot = config_directory
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "snapshots");
    if snapshot {
        return config_directory
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .and_then(|revision| valid_metadata_text(&revision, 128));
    }
    None
}

fn enrich_candidate(root: &KnownModelRoot, candidate: &mut ModelCandidate) {
    if candidate
        .catalog
        .as_ref()
        .is_some_and(|metadata| metadata.adapter == CatalogKind::Ollama)
    {
        enrich_gguf(candidate, CatalogKind::Ollama);
        return;
    }
    let path = Path::new(&candidate.path);
    if let Some((config, model_root, config_directory)) = huggingface_config(&root.path, path) {
        if let Ok(mut metadata) = read_huggingface_config(&config) {
            metadata.name = model_root
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| valid_metadata_text(name, 256));
            metadata.revision = huggingface_revision(&model_root, &config_directory);
            candidate.catalog = Some(metadata);
            enrich_gguf(candidate, CatalogKind::HuggingFace);
            return;
        }
    }
    if let Some(adapter) = root.adapter {
        enrich_gguf(candidate, adapter);
    }
}

pub(crate) fn discover_known_model_root_entries_in(
    roots: Vec<KnownModelRoot>,
) -> Result<Vec<ModelCandidate>, String> {
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for root in roots {
        let Ok(metadata) = std::fs::symlink_metadata(&root.path) else {
            continue;
        };
        if !metadata.file_type().is_dir() {
            continue;
        }
        match discover_model_files(root.path.to_string_lossy().to_string()) {
            Ok(mut found) => {
                for candidate in &mut found {
                    enrich_candidate(&root, candidate);
                }
                files.append(&mut found);
            }
            Err(error) => errors.push(format!("{}: {error}", root.path.display())),
        }
    }
    files.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.path.cmp(&b.path))
    });
    files.dedup_by(|a, b| a.path == b.path);
    files.truncate(256);
    if files.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(files)
}

#[cfg(test)]
pub(crate) fn discover_known_model_files_in(
    roots: Vec<PathBuf>,
) -> Result<Vec<ModelCandidate>, String> {
    discover_known_model_root_entries_in(
        roots
            .into_iter()
            .map(|path| KnownModelRoot {
                path,
                adapter: None,
            })
            .collect(),
    )
}

/// List only local regular GGUF files without following symlinks.
/// Read-only, bounded enumeration; no model is loaded during discovery.
fn ollama_candidates(root: &std::path::Path, files: &mut Vec<ModelCandidate>) {
    for store in [
        root.join(".ollama/models"),
        root.join("models"),
        root.to_path_buf(),
    ] {
        let manifests = store.join("manifests");
        let mut stack = vec![(manifests.clone(), 0u8)];
        let mut visited = 0usize;
        while let Some((dir, depth)) = stack.pop() {
            if depth > 12 || visited >= 20000 || files.len() >= 256 {
                break;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                visited += 1;
                if visited >= 20000 || files.len() >= 256 {
                    break;
                }
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_dir() {
                    stack.push((entry.path(), depth + 1));
                    continue;
                }
                if !kind.is_file() || !entry.metadata().is_ok_and(|m| m.len() <= 1024 * 1024) {
                    continue;
                }
                let Ok(raw) = std::fs::read(entry.path()) else {
                    continue;
                };
                let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&raw) else {
                    continue;
                };
                let Some(layers) = manifest["layers"].as_array() else {
                    continue;
                };
                if layers.len() > 64 {
                    continue;
                }
                for layer in layers {
                    if layer["mediaType"].as_str() != Some("application/vnd.ollama.image.model") {
                        continue;
                    }
                    let Some(digest) = layer["digest"]
                        .as_str()
                        .and_then(|s| s.strip_prefix("sha256:"))
                    else {
                        continue;
                    };
                    if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
                        continue;
                    }
                    let path = store.join("blobs").join(format!("sha256-{digest}"));
                    let Ok(meta) = std::fs::symlink_metadata(&path) else {
                        continue;
                    };
                    if !meta.file_type().is_file()
                        || meta.len() < 64
                        || local_inference::validate_model_kind(&path).is_err()
                    {
                        continue;
                    }
                    let path_string = path.to_string_lossy().to_string();
                    if files.iter().any(|m| m.path == path_string) {
                        continue;
                    }
                    let manifest_path = entry.path();
                    let name = manifest_path
                        .strip_prefix(&manifests)
                        .unwrap_or(&manifest_path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    let single = serde_json::json!({"layers": [layer.clone()]});
                    let Ok(mut catalog) =
                        parse_ollama_manifest(&serde_json::to_vec(&single).unwrap_or_default())
                    else {
                        continue;
                    };
                    catalog.name = valid_metadata_text(&name, 256);
                    catalog.revision = manifest_path
                        .file_name()
                        .and_then(|value| value.to_str())
                        .and_then(|value| valid_metadata_text(value, 128));
                    files.push(ModelCandidate {
                        name: format!("Ollama: {name}"),
                        path: path_string,
                        size_bytes: meta.len().to_string(),
                        catalog: Some(catalog),
                    });
                    if let Some(candidate) = files.last_mut() {
                        enrich_gguf(candidate, CatalogKind::Ollama);
                    }
                }
            }
        }
    }
}

pub(crate) fn discover_model_files(directory: String) -> Result<Vec<ModelCandidate>, String> {
    if directory.trim().is_empty() {
        return discover_known_model_root_entries_in(known_model_roots());
    }
    let root = PathBuf::from(directory.trim());
    if !root.is_absolute() {
        return Err("Укажите абсолютный путь к каталогу GGUF".into());
    }
    let metadata = std::fs::symlink_metadata(&root).map_err(|e| format!("Каталог моделей: {e}"))?;
    if !metadata.file_type().is_dir() {
        return Err("Путь к моделям не является обычным каталогом".into());
    }
    let mut stack = vec![(root.clone(), 0u8)];
    let mut files = Vec::new();
    let mut visited = 0usize;
    'scan: while let Some((folder, depth)) = stack.pop() {
        for entry in std::fs::read_dir(&folder)
            .map_err(|e| format!("Чтение каталога {}: {e}", folder.display()))?
        {
            visited += 1;
            if visited > 20_000 {
                return Err("Слишком много файлов в каталоге моделей (лимит 20000)".into());
            }
            let entry = entry.map_err(|e| format!("Список моделей: {e}"))?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                if depth < 16 {
                    stack.push((entry.path(), depth + 1));
                }
                continue;
            }
            if !kind.is_file()
                || !entry
                    .path()
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
            {
                continue;
            }
            let size = entry.metadata().map_err(|e| e.to_string())?.len();
            if size < 64 {
                continue;
            }
            if local_inference::validate_model_kind(&entry.path()).is_err() {
                continue;
            }
            files.push(ModelCandidate {
                name: entry.file_name().to_string_lossy().to_string(),
                path: entry.path().to_string_lossy().to_string(),
                size_bytes: size.to_string(),
                catalog: None,
            });
            if files.len() == 256 {
                break 'scan;
            }
        }
    }
    ollama_candidates(&root, &mut files);
    let known_root = KnownModelRoot {
        path: root.clone(),
        adapter: None,
    };
    for candidate in &mut files {
        enrich_candidate(&known_root, candidate);
    }
    files.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.path.cmp(&b.path))
    });
    files.dedup_by(|a, b| a.path == b.path);
    files.truncate(256);
    Ok(files)
}
