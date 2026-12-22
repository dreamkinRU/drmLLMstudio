use crate::local_inference;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelCandidate {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) size_bytes: String,
}

/// List only local regular GGUF files without following symlinks.
/// Read-only, bounded enumeration; no model is loaded during discovery.
fn ollama_candidates(root: &std::path::Path, files: &mut Vec<ModelCandidate>) {
    for store in [root.join(".ollama/models"), root.join("models"), root.to_path_buf()] {
        let manifests = store.join("manifests");
        let mut stack = vec![(manifests.clone(), 0u8)];
        let mut visited = 0usize;
        while let Some((dir, depth)) = stack.pop() {
            if depth > 12 || visited >= 20000 || files.len() >= 256 { break; }
            let Ok(entries) = std::fs::read_dir(&dir) else { continue; };
            for entry in entries.flatten() {
                visited += 1;
                if visited >= 20000 || files.len() >= 256 { break; }
                let Ok(kind) = entry.file_type() else { continue; };
                if kind.is_dir() { stack.push((entry.path(), depth + 1)); continue; }
                if !kind.is_file() || !entry.metadata().is_ok_and(|m| m.len() <= 1024 * 1024) { continue; }
                let Ok(raw) = std::fs::read(entry.path()) else { continue; };
                let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&raw) else { continue; };
                let Some(layers) = manifest["layers"].as_array() else { continue; };
                for layer in layers {
                    if layer["mediaType"].as_str() != Some("application/vnd.ollama.image.model") { continue; }
                    let Some(digest) = layer["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")) else { continue; };
                    if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) { continue; }
                    let path = store.join("blobs").join(format!("sha256-{digest}"));
                    let Ok(meta) = std::fs::symlink_metadata(&path) else { continue; };
                    if !meta.file_type().is_file() || meta.len() < 64 || local_inference::validate_model_kind(&path).is_err() { continue; }
                    let path_string = path.to_string_lossy().to_string();
                    if files.iter().any(|m| m.path == path_string) { continue; }
                    let manifest_path = entry.path();
                    let name = manifest_path.strip_prefix(&manifests).unwrap_or(&manifest_path).to_string_lossy().replace('\\', "/");
                    files.push(ModelCandidate { name: format!("Ollama: {name}"), path: path_string, size_bytes: meta.len().to_string() });
                }
            }
        }
    }
}

pub(crate) fn discover_model_files(directory: String) -> Result<Vec<ModelCandidate>, String> {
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
        for entry in std::fs::read_dir(&folder).map_err(|e| format!("Чтение каталога {}: {e}", folder.display()))? {
            visited += 1;
            if visited > 20_000 { return Err("Слишком много файлов в каталоге моделей (лимит 20000)".into()); }
            let entry = entry.map_err(|e| format!("Список моделей: {e}"))?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_symlink() { continue; }
            if kind.is_dir() {
                if depth < 16 { stack.push((entry.path(), depth + 1)); }
                continue;
            }
            if !kind.is_file() || !entry.path().extension().and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("gguf")) { continue; }
            let size = entry.metadata().map_err(|e| e.to_string())?.len();
            if size < 64 { continue; }
            if local_inference::validate_model_kind(&entry.path()).is_err() { continue; }
            files.push(ModelCandidate {
                name: entry.file_name().to_string_lossy().to_string(),
                path: entry.path().to_string_lossy().to_string(),
                size_bytes: size.to_string(),
            });
            if files.len() == 256 { break 'scan; }
        }
    }
    ollama_candidates(&root, &mut files);
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.path.cmp(&b.path)));
    Ok(files)
}
