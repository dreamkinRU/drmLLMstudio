//! SQLite-backed memory store. Own database file and own schema, separate
//! from drm-storage's database; no shared migrations are touched.
//! Single connection, transactional writes, bounded reads. Reads are
//! fail-closed: corrupt rows surface `Incompatible`, never silent defaults.

use crate::types::{
    valid_id, valid_key, valid_value, ContentType, MemoryEntry, MemoryError, MemoryResult,
    MemoryScope, MemorySource, Provenance, MAX_VALUE_LEN,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const MAX_ENTRIES_PER_SCOPE: u64 = 65536;
pub const MAX_QUERY_LIMIT: u32 = 1024;
/// Maximum entries returned by `export_all`. Larger stores must be exported
/// per scope via `list`; export fails closed instead of truncating.
pub const MAX_EXPORT_ENTRIES: u32 = 65536;
const APPLICATION_ID: i64 = 0x44524d4d; // "DRMM"
const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    definition TEXT NOT NULL
);
CREATE TABLE memory_entries (
    id TEXT PRIMARY KEY NOT NULL,
    scope TEXT NOT NULL CHECK(scope IN ('user','project','agent')),
    scope_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    content_type TEXT NOT NULL CHECK(content_type IN ('text','document','code')),
    source TEXT NOT NULL CHECK(source IN ('manual','imported','inferred')),
    created_at_unix_ms INTEGER NOT NULL CHECK(created_at_unix_ms >= 0),
    updated_at_unix_ms INTEGER NOT NULL CHECK(updated_at_unix_ms >= 0),
    revision INTEGER NOT NULL CHECK(revision >= 1),
    provenance_json TEXT,
    UNIQUE(scope, scope_id, key)
);
CREATE INDEX memory_entries_by_scope ON memory_entries(scope, scope_id);
CREATE TABLE rag_retrievals (
    id TEXT PRIMARY KEY NOT NULL,
    query TEXT NOT NULL,
    entry_ids_json TEXT NOT NULL,
    created_at_unix_ms INTEGER NOT NULL CHECK(created_at_unix_ms >= 0)
);
";

fn scope_str(scope: MemoryScope) -> &'static str {
    scope.as_str()
}

fn parse_scope(raw: &str) -> MemoryResult<MemoryScope> {
    match raw {
        "user" => Ok(MemoryScope::User),
        "project" => Ok(MemoryScope::Project),
        "agent" => Ok(MemoryScope::Agent),
        _ => Err(MemoryError::Incompatible),
    }
}

fn parse_content_type(raw: &str) -> MemoryResult<ContentType> {
    match raw {
        "text" => Ok(ContentType::Text),
        "document" => Ok(ContentType::Document),
        "code" => Ok(ContentType::Code),
        _ => Err(MemoryError::Incompatible),
    }
}

fn parse_source(raw: &str) -> MemoryResult<MemorySource> {
    match raw {
        "manual" => Ok(MemorySource::Manual),
        "imported" => Ok(MemorySource::Imported),
        "inferred" => Ok(MemorySource::Inferred),
        _ => Err(MemoryError::Incompatible),
    }
}

/// Raw database row. Conversion into `MemoryEntry` is fail-closed: any
/// unexpected enum value or corrupt JSON returns `Incompatible` rather than
/// silently substituting a default that could cross scope boundaries.
struct RawEntry {
    id: String,
    scope: String,
    scope_id: String,
    key: String,
    value: String,
    content_type: String,
    source: String,
    created_at_unix_ms: u64,
    updated_at_unix_ms: u64,
    revision: u64,
    provenance_json: Option<String>,
}

impl RawEntry {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            scope: row.get(1)?,
            scope_id: row.get(2)?,
            key: row.get(3)?,
            value: row.get(4)?,
            content_type: row.get(5)?,
            source: row.get(6)?,
            created_at_unix_ms: row.get(7)?,
            updated_at_unix_ms: row.get(8)?,
            revision: row.get(9)?,
            provenance_json: row.get(10)?,
        })
    }

    fn into_entry(self) -> MemoryResult<MemoryEntry> {
        let provenance = match self.provenance_json {
            Some(json) => Some(serde_json::from_str::<Provenance>(&json)?),
            None => None,
        };
        Ok(MemoryEntry {
            id: self.id,
            scope: parse_scope(&self.scope)?,
            scope_id: self.scope_id,
            key: self.key,
            value: self.value,
            content_type: parse_content_type(&self.content_type)?,
            source: parse_source(&self.source)?,
            created_at_unix_ms: self.created_at_unix_ms,
            updated_at_unix_ms: self.updated_at_unix_ms,
            revision: self.revision,
            provenance,
        })
    }
}

/// Escapes LIKE wildcards so a search query is matched literally.
fn escape_like(query: &str) -> String {
    let mut out = String::with_capacity(query.len());
    for c in query.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            _ => out.push(c),
        }
    }
    out
}

/// Inserts one entry inside the caller's transaction, enforcing the
/// per-(scope, scope_id) cap and mapping constraint violations to `Duplicate`.
fn insert_entry(tx: &Transaction, entry: &MemoryEntry) -> MemoryResult<()> {
    let count: i64 = tx.query_row(
        "SELECT count(*) FROM memory_entries WHERE scope=?1 AND scope_id=?2",
        params![scope_str(entry.scope), entry.scope_id],
        |r| r.get(0),
    )?;
    if count >= MAX_ENTRIES_PER_SCOPE as i64 {
        return Err(MemoryError::Limit);
    }
    let provenance_json = entry
        .provenance
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    match tx.execute(
        "INSERT INTO memory_entries(id,scope,scope_id,key,value,content_type,source,\
         created_at_unix_ms,updated_at_unix_ms,revision,provenance_json) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            entry.id,
            scope_str(entry.scope),
            entry.scope_id,
            entry.key,
            entry.value,
            entry.content_type.as_str(),
            entry.source.as_str(),
            entry.created_at_unix_ms,
            entry.updated_at_unix_ms,
            entry.revision,
            provenance_json,
        ],
    ) {
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(err, _))
            if err.extended_code == 2067 || err.extended_code == 1555 =>
        {
            Err(MemoryError::Duplicate)
        }
        Err(e) => Err(e.into()),
    }
}

pub struct MemoryStore {
    db: Connection,
    path: PathBuf,
}

impl MemoryStore {
    /// Opens (or creates) the memory database at `path`. Fail-closed on
    /// foreign or incompatible files: an existing non-memory DB is rejected.
    pub fn open(path: PathBuf) -> MemoryResult<Self> {
        let mut db = Connection::open(&path)?;
        db.busy_timeout(Duration::from_secs(2))?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        db.pragma_update(None, "synchronous", "FULL")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let app: i64 = tx.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if version == 0 && app == 0 {
            let count: i64 = tx.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )?;
            if count != 0 {
                return Err(MemoryError::Incompatible);
            }
            tx.execute_batch(SCHEMA)?;
            tx.execute("INSERT INTO schema_migrations VALUES(1,?1)", [SCHEMA])?;
            tx.pragma_update(None, "application_id", APPLICATION_ID)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        } else if version == SCHEMA_VERSION && app == APPLICATION_ID {
            let definition: String = tx.query_row(
                "SELECT definition FROM schema_migrations WHERE version=1",
                [],
                |r| r.get(0),
            )?;
            if definition != SCHEMA {
                return Err(MemoryError::Incompatible);
            }
            let check: String = tx.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
            if check != "ok" {
                return Err(MemoryError::Incompatible);
            }
        } else {
            return Err(MemoryError::Incompatible);
        }
        tx.commit()?;
        Ok(Self { db, path })
    }

    pub fn in_memory() -> MemoryResult<Self> {
        Self::open(PathBuf::from(":memory:"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    const SELECT: &'static str = "SELECT id,scope,scope_id,key,value,content_type,source,\
         created_at_unix_ms,updated_at_unix_ms,revision,provenance_json FROM memory_entries";

    /// Insert a new entry. Duplicate (scope, scope_id, key) or id is rejected.
    pub fn put(&mut self, entry: &MemoryEntry) -> MemoryResult<()> {
        entry_validate(entry)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        insert_entry(&tx, entry)?;
        tx.commit()?;
        Ok(())
    }

    /// Inserts all entries in a single transaction. Any failure rolls the
    /// whole batch back; partial imports are impossible.
    pub fn put_batch(&mut self, entries: &[MemoryEntry]) -> MemoryResult<usize> {
        for entry in entries {
            entry_validate(entry)?;
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for entry in entries {
            insert_entry(&tx, entry)?;
        }
        tx.commit()?;
        Ok(entries.len())
    }

    /// Replaces all entries and retrieval records in a single transaction.
    /// Any failure rolls back, preserving the previous contents.
    pub fn replace_all(&mut self, entries: &[MemoryEntry]) -> MemoryResult<usize> {
        for entry in entries {
            entry_validate(entry)?;
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("DELETE FROM rag_retrievals", [])?;
        tx.execute("DELETE FROM memory_entries", [])?;
        for entry in entries {
            insert_entry(&tx, entry)?;
        }
        tx.commit()?;
        Ok(entries.len())
    }

    /// Optimistic-concurrency update: succeeds only when the stored revision
    /// equals `expected_revision`. The stored revision is incremented.
    pub fn update(
        &mut self,
        scope: MemoryScope,
        scope_id: &str,
        key: &str,
        expected_revision: u64,
        new_value: &str,
        now_unix_ms: u64,
    ) -> MemoryResult<MemoryEntry> {
        if !valid_id(scope_id)
            || !valid_key(key)
            || !valid_value(new_value)
            || expected_revision == 0
        {
            return Err(MemoryError::InvalidInput);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE memory_entries SET value=?1, updated_at_unix_ms=?2, revision=revision+1 \
             WHERE scope=?3 AND scope_id=?4 AND key=?5 AND revision=?6",
            params![
                new_value,
                now_unix_ms,
                scope_str(scope),
                scope_id,
                key,
                expected_revision,
            ],
        )?;
        if changed != 1 {
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM memory_entries WHERE scope=?1 AND scope_id=?2 AND key=?3",
                    params![scope_str(scope), scope_id, key],
                    |r| r.get(0),
                )
                .optional()?;
            return Err(if exists.is_some() {
                MemoryError::Conflict
            } else {
                MemoryError::Missing
            });
        }
        let entry = tx
            .query_row(
                &format!("{} WHERE scope=?1 AND scope_id=?2 AND key=?3", Self::SELECT),
                params![scope_str(scope), scope_id, key],
                RawEntry::from_row,
            )
            .optional()?
            .ok_or(MemoryError::Missing)?
            .into_entry()?;
        tx.commit()?;
        Ok(entry)
    }

    pub fn get(&self, scope: MemoryScope, scope_id: &str, key: &str) -> MemoryResult<MemoryEntry> {
        if !valid_id(scope_id) || !valid_key(key) {
            return Err(MemoryError::InvalidInput);
        }
        self.db
            .query_row(
                &format!("{} WHERE scope=?1 AND scope_id=?2 AND key=?3", Self::SELECT),
                params![scope_str(scope), scope_id, key],
                RawEntry::from_row,
            )
            .optional()?
            .ok_or(MemoryError::Missing)?
            .into_entry()
    }

    pub fn get_by_id(&self, id: &str) -> MemoryResult<MemoryEntry> {
        if !valid_id(id) {
            return Err(MemoryError::InvalidInput);
        }
        self.db
            .query_row(
                &format!("{} WHERE id=?1", Self::SELECT),
                [id],
                RawEntry::from_row,
            )
            .optional()?
            .ok_or(MemoryError::Missing)?
            .into_entry()
    }

    pub fn delete(&mut self, scope: MemoryScope, scope_id: &str, key: &str) -> MemoryResult<bool> {
        if !valid_id(scope_id) || !valid_key(key) {
            return Err(MemoryError::InvalidInput);
        }
        let changed = self.db.execute(
            "DELETE FROM memory_entries WHERE scope=?1 AND scope_id=?2 AND key=?3",
            params![scope_str(scope), scope_id, key],
        )?;
        Ok(changed > 0)
    }

    /// Lists entries within one scope, ordered by key. Bounded by `limit`.
    pub fn list(
        &self,
        scope: MemoryScope,
        scope_id: &str,
        limit: u32,
    ) -> MemoryResult<Vec<MemoryEntry>> {
        if !valid_id(scope_id) || limit == 0 || limit > MAX_QUERY_LIMIT {
            return Err(MemoryError::InvalidInput);
        }
        let mut statement = self.db.prepare(&format!(
            "{} WHERE scope=?1 AND scope_id=?2 ORDER BY key LIMIT ?3",
            Self::SELECT
        ))?;
        let rows = statement.query_map(
            params![scope_str(scope), scope_id, limit],
            RawEntry::from_row,
        )?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?.into_entry()?);
        }
        Ok(entries)
    }

    /// Substring search over keys and values within a scope (history search).
    /// Case-insensitive; LIKE wildcards in the query are escaped and matched
    /// literally; bounded; never fabricates matches.
    pub fn search(
        &self,
        scope: MemoryScope,
        scope_id: &str,
        query: &str,
        limit: u32,
    ) -> MemoryResult<Vec<MemoryEntry>> {
        if !valid_id(scope_id) || query.is_empty() || limit == 0 || limit > MAX_QUERY_LIMIT {
            return Err(MemoryError::InvalidInput);
        }
        if query.len() > MAX_VALUE_LEN {
            return Err(MemoryError::InvalidInput);
        }
        let pattern = format!("%{}%", escape_like(&query.to_lowercase()));
        let mut statement = self.db.prepare(&format!(
            "{} WHERE scope=?1 AND scope_id=?2 AND (lower(key) LIKE ?3 ESCAPE '\\' OR lower(value) LIKE ?3 ESCAPE '\\') \
             ORDER BY updated_at_unix_ms DESC, key LIMIT ?4",
            Self::SELECT
        ))?;
        let rows = statement.query_map(
            params![scope_str(scope), scope_id, pattern, limit],
            RawEntry::from_row,
        )?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?.into_entry()?);
        }
        Ok(entries)
    }

    pub fn count(&self, scope: MemoryScope, scope_id: &str) -> MemoryResult<u64> {
        if !valid_id(scope_id) {
            return Err(MemoryError::InvalidInput);
        }
        let count: i64 = self.db.query_row(
            "SELECT count(*) FROM memory_entries WHERE scope=?1 AND scope_id=?2",
            params![scope_str(scope), scope_id],
            |r| r.get(0),
        )?;
        u64::try_from(count).map_err(|_| MemoryError::Incompatible)
    }

    /// Deletes entries whose `updated_at_unix_ms` is older than `cutoff`.
    /// Returns the number removed.
    pub fn delete_older_than(&mut self, cutoff_unix_ms: u64) -> MemoryResult<u64> {
        let changed = self.db.execute(
            "DELETE FROM memory_entries WHERE updated_at_unix_ms < ?1",
            [cutoff_unix_ms],
        )?;
        u64::try_from(changed).map_err(|_| MemoryError::Incompatible)
    }

    /// Deletes the `excess` least-recently-updated entries within one scope,
    /// oldest first, in a single statement. Returns the number removed.
    pub fn delete_oldest_excess(
        &mut self,
        scope: MemoryScope,
        scope_id: &str,
        excess: u64,
    ) -> MemoryResult<u64> {
        if !valid_id(scope_id) {
            return Err(MemoryError::InvalidInput);
        }
        if excess == 0 {
            return Ok(0);
        }
        let excess = i64::try_from(excess).map_err(|_| MemoryError::InvalidInput)?;
        let changed = self.db.execute(
            "DELETE FROM memory_entries WHERE scope=?1 AND scope_id=?2 AND key IN (\
             SELECT key FROM memory_entries WHERE scope=?1 AND scope_id=?2 \
             ORDER BY updated_at_unix_ms ASC, key ASC LIMIT ?3)",
            params![scope_str(scope), scope_id, excess],
        )?;
        u64::try_from(changed).map_err(|_| MemoryError::Incompatible)
    }

    /// Records a RAG retrieval event for provenance auditing.
    pub fn record_retrieval(
        &mut self,
        id: &str,
        query: &str,
        entry_ids: &[String],
        now_unix_ms: u64,
    ) -> MemoryResult<()> {
        if !valid_id(id) || query.is_empty() || entry_ids.len() > 256 {
            return Err(MemoryError::InvalidInput);
        }
        if entry_ids.iter().any(|entry_id| !valid_id(entry_id)) {
            return Err(MemoryError::InvalidInput);
        }
        let json = serde_json::to_string(entry_ids)?;
        self.db.execute(
            "INSERT INTO rag_retrievals(id,query,entry_ids_json,created_at_unix_ms) \
             VALUES(?1,?2,?3,?4)",
            params![id, query, json, now_unix_ms],
        )?;
        Ok(())
    }

    /// Lists recorded retrieval events, newest first. Bounded. Corrupt JSON
    /// in a stored record surfaces `Incompatible`, never an empty record.
    pub fn list_retrievals(&self, limit: u32) -> MemoryResult<Vec<crate::rag::RetrievalRecord>> {
        if limit == 0 || limit > MAX_QUERY_LIMIT {
            return Err(MemoryError::InvalidInput);
        }
        let mut statement = self.db.prepare(
            "SELECT id,query,entry_ids_json,created_at_unix_ms FROM rag_retrievals \
             ORDER BY created_at_unix_ms DESC, id LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, u64>(3)?,
            ))
        })?;
        let mut records = Vec::new();
        for row in rows {
            let (id, query, entry_ids_json, created_at_unix_ms) = row?;
            let entry_ids: Vec<String> = serde_json::from_str(&entry_ids_json)?;
            records.push(crate::rag::RetrievalRecord {
                id,
                query,
                entry_ids,
                created_at_unix_ms,
            });
        }
        Ok(records)
    }

    /// All entries across scopes, ordered by (scope, scope_id, key). Fails
    /// with `Limit` when the store holds more than MAX_EXPORT_ENTRIES
    /// entries; larger stores must be exported per scope via `list`.
    pub fn export_all(&self) -> MemoryResult<Vec<MemoryEntry>> {
        let mut statement = self.db.prepare(&format!(
            "{} ORDER BY scope, scope_id, key LIMIT ?1",
            Self::SELECT
        ))?;
        let rows = statement.query_map([MAX_EXPORT_ENTRIES + 1], RawEntry::from_row)?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?.into_entry()?);
        }
        if entries.len() > MAX_EXPORT_ENTRIES as usize {
            return Err(MemoryError::Limit);
        }
        Ok(entries)
    }

    /// Removes every entry and retrieval record in a single transaction.
    pub fn clear(&mut self) -> MemoryResult<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("DELETE FROM rag_retrievals", [])?;
        tx.execute("DELETE FROM memory_entries", [])?;
        tx.commit()?;
        Ok(())
    }
}

fn entry_validate(entry: &MemoryEntry) -> MemoryResult<()> {
    if !valid_id(&entry.id)
        || !valid_id(&entry.scope_id)
        || !valid_key(&entry.key)
        || !valid_value(&entry.value)
        || entry.revision == 0
    {
        return Err(MemoryError::InvalidInput);
    }
    Ok(())
}
