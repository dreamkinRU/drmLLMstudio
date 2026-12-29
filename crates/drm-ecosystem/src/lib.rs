//! drm-ecosystem — WP A7: контракт интеграции с drmBuildManager (Builder).
//!
//! Аудит Builder (dreamkinRU/drmBuildManager): Portable-сборщик, run manifest
//! на каждый успешный build (workspace/profile/revision + SHA-256 всех outputs),
//! запуск EXE только по проверенному manifest. Этот крейт — сторона Studio:
//! discovery инсталляции Builder, project ID, exact revision, проверка run manifest,
//! launch contract (запрос/статус сборки), пути logs/artifacts, version compatibility.
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const PROJECT_ID: &str = "drmLLMstudio";
/// Минимальная совместимая версия Builder (semver MAJOR.MINOR.PATCH).
pub const MIN_BUILDER_VERSION: (u32, u32, u32) = (0, 1, 29);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision(String);

impl Revision {
    pub fn new(sha: &str) -> Result<Self, EcosystemError> {
        let ok = sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit());
        if !ok {
            return Err(EcosystemError::InvalidRevision);
        }
        Ok(Self(sha.to_ascii_lowercase()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildProfile {
    Fast,
    Production,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ManifestOutput {
    pub name: String,
    pub path: String,
    pub sha256: String,
    pub size_bytes: u64,
}

/// Run manifest drmBuildManager: последний успешный build для workspace/profile.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RunManifest {
    pub schema: u32,
    pub project: String,
    pub revision: String,
    pub profile: String,
    pub outputs: Vec<ManifestOutput>,
    pub created_unix_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildStatus {
    Idle,
    Running,
    Success,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BuildRequest {
    pub project: String,
    pub revision: String,
    pub profile: BuildProfile,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BuilderInfo {
    pub root: PathBuf,
    pub version: String,
    pub available: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EcosystemError {
    BuilderNotFound,
    InvalidRevision,
    ManifestMismatch,
    OutputHashMismatch(String),
    OutputSizeMismatch(String),
    IncompatibleVersion(String),
    Io(String),
}

/// Discovery: известные portable-локации drmBuildManager под root (в тестах — tmp dir).
pub fn discover_builder(root: &Path) -> BuilderInfo {
    let candidates = [
        root.join("drmBuildManager").join("drmBuildManager.exe"),
        root.join("drmBuildManager.exe"),
        root.join("Programs")
            .join("drmBuildManager")
            .join("drmBuildManager.exe"),
    ];
    for c in candidates {
        if c.is_file() {
            let dir = c.parent().unwrap_or(root).to_path_buf();
            return BuilderInfo {
                root: dir.clone(),
                version: read_builder_version(&dir),
                available: true,
            };
        }
    }
    BuilderInfo {
        root: root.to_path_buf(),
        version: String::new(),
        available: false,
    }
}

fn read_builder_version(root: &Path) -> String {
    let v = root.join("version.txt");
    std::fs::read_to_string(v)
        .ok()
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

pub fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let v = v.strip_prefix('v').unwrap_or(v);
    let mut parts = v.split('.');
    let maj = parts.next()?.parse().ok()?;
    let min = parts.next()?.parse().ok()?;
    let pat = parts.next()?.parse().ok()?;
    Some((maj, min, pat))
}

/// Версионная совместимость Builder со Studio.
pub fn is_compatible(builder_version: &str) -> Result<(), EcosystemError> {
    match parse_version(builder_version) {
        Some(v) if v >= MIN_BUILDER_VERSION => Ok(()),
        Some(_) => Err(EcosystemError::IncompatibleVersion(
            builder_version.to_string(),
        )),
        None => Err(EcosystemError::IncompatibleVersion(
            builder_version.to_string(),
        )),
    }
}

pub fn sha256_file(path: &Path) -> Result<String, EcosystemError> {
    let data = std::fs::read(path).map_err(|e| EcosystemError::Io(e.to_string()))?;
    Ok(format!("{:x}", Sha256::digest(&data)))
}

/// Проверка run manifest: project, exact revision, SHA-256 и размер каждого output.
pub fn verify_run_manifest(
    manifest: &RunManifest,
    expected_revision: &Revision,
    base_dir: &Path,
) -> Result<(), EcosystemError> {
    if manifest.project != PROJECT_ID {
        return Err(EcosystemError::ManifestMismatch);
    }
    if manifest.revision != expected_revision.as_str() {
        return Err(EcosystemError::ManifestMismatch);
    }
    for out in &manifest.outputs {
        let p = base_dir.join(&out.path);
        let actual = sha256_file(&p)?;
        if actual != out.sha256.to_ascii_lowercase() {
            return Err(EcosystemError::OutputHashMismatch(out.name.clone()));
        }
        let size = std::fs::metadata(&p)
            .map_err(|e| EcosystemError::Io(e.to_string()))?
            .len();
        if size != out.size_bytes {
            return Err(EcosystemError::OutputSizeMismatch(out.name.clone()));
        }
    }
    Ok(())
}

/// Launch contract: запрос сборки у Builder (Studio формирует, Builder исполняет CLI/manifest).
pub fn build_request(revision: &Revision, profile: BuildProfile) -> BuildRequest {
    BuildRequest {
        project: PROJECT_ID.to_string(),
        revision: revision.as_str().to_string(),
        profile,
    }
}

/// Пути logs/artifacts для конкретной сборки (соглашение Builder).
pub fn build_artifacts_dir(root: &Path, revision: &Revision, profile: BuildProfile) -> PathBuf {
    root.join("release")
        .join(revision.as_str())
        .join(match profile {
            BuildProfile::Fast => "fast",
            BuildProfile::Production => "production",
        })
}
