//! Memory contract: scoped entries (user / project / agent) with explicit
//! provenance. No fabricated metadata; unknown fields stay `None`.

use serde::{Deserialize, Serialize};

pub const MAX_ID_LEN: usize = 128;
pub const MAX_KEY_LEN: usize = 256;
pub const MAX_VALUE_LEN: usize = 1024 * 1024;
pub const MAX_PROVENANCE_SOURCES: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryScope {
    User,
    Project,
    Agent,
}

impl MemoryScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Project => "project",
            Self::Agent => "agent",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Text,
    Document,
    Code,
}

impl ContentType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Document => "document",
            Self::Code => "code",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemorySource {
    Manual,
    Imported,
    Inferred,
}

impl MemorySource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Imported => "imported",
            Self::Inferred => "inferred",
        }
    }
}

/// RAG provenance: which source documents an entry was derived from.
/// Empty source list means the entry has no recorded derivation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub source_document_ids: Vec<String>,
    pub generated_at_unix_ms: u64,
    pub generator: String,
}

impl Provenance {
    pub fn new(
        source_document_ids: Vec<String>,
        generated_at_unix_ms: u64,
        generator: &str,
    ) -> Result<Self, MemoryError> {
        if source_document_ids.len() > MAX_PROVENANCE_SOURCES
            || source_document_ids.iter().any(|id| !valid_id(id))
        {
            return Err(MemoryError::InvalidInput);
        }
        if generator.is_empty() || generator.len() > MAX_ID_LEN {
            return Err(MemoryError::InvalidInput);
        }
        Ok(Self {
            source_document_ids,
            generated_at_unix_ms,
            generator: generator.to_string(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct MemoryEntry {
    pub id: String,
    pub scope: MemoryScope,
    /// Owner within the scope: user id, project id or agent id.
    pub scope_id: String,
    pub key: String,
    pub value: String,
    pub content_type: ContentType,
    pub source: MemorySource,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
    /// Monotonic revision for optimistic concurrency; starts at 1.
    #[serde(default = "initial_revision")]
    pub revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
}

const fn initial_revision() -> u64 {
    1
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID_LEN && !id.chars().any(char::is_control)
}

pub fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY_LEN && !key.chars().any(char::is_control)
}

pub fn valid_value(value: &str) -> bool {
    value.len() <= MAX_VALUE_LEN
}

impl MemoryEntry {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: &str,
        scope: MemoryScope,
        scope_id: &str,
        key: &str,
        value: &str,
        content_type: ContentType,
        source: MemorySource,
        now_unix_ms: u64,
        provenance: Option<Provenance>,
    ) -> Result<Self, MemoryError> {
        if !valid_id(id) || !valid_id(scope_id) || !valid_key(key) || !valid_value(value) {
            return Err(MemoryError::InvalidInput);
        }
        Ok(Self {
            id: id.to_string(),
            scope,
            scope_id: scope_id.to_string(),
            key: key.to_string(),
            value: value.to_string(),
            content_type,
            source,
            created_at_unix_ms: now_unix_ms,
            updated_at_unix_ms: now_unix_ms,
            revision: initial_revision(),
            provenance,
        })
    }

    /// Scope-qualified identity: entries are unique per (scope, scope_id, key).
    pub fn scope_key(&self) -> (MemoryScope, &str, &str) {
        (self.scope, &self.scope_id, &self.key)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryError {
    InvalidInput,
    Duplicate,
    Missing,
    Conflict,
    Limit,
    Database,
    Incompatible,
    Io,
}

impl From<rusqlite::Error> for MemoryError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

/// Composition-boundary conversions: domain errors from the shared contract
/// and storage crates propagate through memory operations unchanged in
/// category, so callers can handle them uniformly.
impl From<drm_contracts::ContractError> for MemoryError {
    fn from(_: drm_contracts::ContractError) -> Self {
        Self::Incompatible
    }
}

impl From<drm_storage::StorageError> for MemoryError {
    fn from(error: drm_storage::StorageError) -> Self {
        match error {
            drm_storage::StorageError::InvalidInput => Self::InvalidInput,
            drm_storage::StorageError::Conflict => Self::Conflict,
            drm_storage::StorageError::Limit => Self::Limit,
            drm_storage::StorageError::Missing => Self::Missing,
            drm_storage::StorageError::Incompatible => Self::Incompatible,
            _ => Self::Database,
        }
    }
}

impl From<std::io::Error> for MemoryError {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}

impl From<serde_json::Error> for MemoryError {
    fn from(_: serde_json::Error) -> Self {
        Self::Incompatible
    }
}

pub type MemoryResult<T> = Result<T, MemoryError>;
