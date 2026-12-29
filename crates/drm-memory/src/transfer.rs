//! Import / export / backup / restore. Export is deterministic JSON;
//! import is fail-closed (any invalid record rejects the whole batch);
//! backup copies the database file; restore validates before replacing.

use crate::store::MemoryStore;
use crate::types::{MemoryEntry, MemoryError, MemoryResult};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const EXPORT_FORMAT_VERSION: u32 = 1;
pub const MAX_IMPORT_ENTRIES: usize = 65536;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct MemoryExport {
    pub format_version: u32,
    pub exported_at_unix_ms: u64,
    pub entries: Vec<MemoryEntry>,
}

impl MemoryExport {
    pub fn new(exported_at_unix_ms: u64, entries: Vec<MemoryEntry>) -> MemoryResult<Self> {
        if entries.len() > MAX_IMPORT_ENTRIES {
            return Err(MemoryError::Limit);
        }
        Ok(Self {
            format_version: EXPORT_FORMAT_VERSION,
            exported_at_unix_ms,
            entries,
        })
    }

    pub fn to_json(&self) -> MemoryResult<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Parses and validates the whole document before returning anything.
    pub fn from_json(json: &str) -> MemoryResult<Self> {
        let export: MemoryExport = serde_json::from_str(json)?;
        if export.format_version != EXPORT_FORMAT_VERSION {
            return Err(MemoryError::Incompatible);
        }
        if export.entries.len() > MAX_IMPORT_ENTRIES {
            return Err(MemoryError::Limit);
        }
        // Validate every entry up front; fail-closed on the first bad record.
        for entry in &export.entries {
            MemoryEntry::new(
                &entry.id,
                entry.scope,
                &entry.scope_id,
                &entry.key,
                &entry.value,
                entry.content_type,
                entry.source,
                entry.created_at_unix_ms,
                entry.provenance.clone(),
            )?;
            if entry.revision == 0 {
                return Err(MemoryError::InvalidInput);
            }
        }
        Ok(export)
    }
}

/// Exports every entry in the store as deterministic JSON.
pub fn export_store(store: &MemoryStore, now_unix_ms: u64) -> MemoryResult<String> {
    let entries = store.export_all()?;
    MemoryExport::new(now_unix_ms, entries)?.to_json()
}

/// Imports entries into the store. Existing (scope, scope_id, key) tuples
/// cause a `Duplicate` error; the caller decides whether to clear first.
/// Returns the number of entries imported.
pub fn import_store(store: &mut MemoryStore, json: &str) -> MemoryResult<usize> {
    let export = MemoryExport::from_json(json)?;
    let mut imported = 0usize;
    for entry in &export.entries {
        store.put(entry)?;
        imported += 1;
    }
    Ok(imported)
}

/// Replaces the store contents with the import (restore semantics):
/// validates first, then clears and inserts in one pass per entry.
pub fn restore_store(store: &mut MemoryStore, json: &str) -> MemoryResult<usize> {
    let export = MemoryExport::from_json(json)?;
    store.clear()?;
    let mut imported = 0usize;
    for entry in &export.entries {
        store.put(entry)?;
        imported += 1;
    }
    Ok(imported)
}

/// File-level backup of the memory database. The source store must not be
/// mid-transaction; SQLite's FULL synchronous mode keeps the file consistent
/// between operations.
pub fn backup_store(store: &MemoryStore, backup_path: &Path) -> MemoryResult<()> {
    if backup_path.as_os_str().is_empty() {
        return Err(MemoryError::InvalidInput);
    }
    std::fs::copy(store.path(), backup_path)?;
    Ok(())
}

/// Restores a database file from a backup copy. Validates the backup by
/// opening it read-only before replacing the live file. The caller must
/// re-open the store afterwards; existing connections are not migrated.
pub fn restore_backup_file(backup_path: &Path, target_path: &Path) -> MemoryResult<()> {
    if backup_path.as_os_str().is_empty() || target_path.as_os_str().is_empty() {
        return Err(MemoryError::InvalidInput);
    }
    // Fail-closed: only a valid memory DB may replace the live file.
    let probe = MemoryStore::open(backup_path.to_path_buf())?;
    drop(probe);
    std::fs::copy(backup_path, target_path)?;
    Ok(())
}
