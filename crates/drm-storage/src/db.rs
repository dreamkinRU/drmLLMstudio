use crate::types::{
    valid_id, GenerationRecord, HistoryEntry, Receipt, StorageError, StorageResult, Write,
    MAX_BATCH_GENERATIONS, MAX_CHECKPOINTS, MAX_FIELD, MAX_HISTORY, MAX_OUTPUT,
};
use drm_contracts::{GenerationState, Sequence};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::PathBuf;
use std::time::Duration;

pub(crate) const SCHEMA: &str = include_str!("schema.sql");
pub(crate) const HISTORY_INDEX: &str =
    "CREATE INDEX generations_by_session ON generations(session_id)";
pub(crate) const OWNERSHIP_V3: &str = "ALTER TABLE sessions ADD COLUMN owner_id TEXT";
pub(crate) const APPLICATION_ID: i64 = 0x44524d53;

#[cfg(test)]
fn migration_fault_point(version: i64) {
    let Ok(selected) = std::env::var("DRM_TEST_MIGRATION_FAULT_AFTER") else {
        return;
    };
    if selected != version.to_string() {
        return;
    }
    if let Some(marker) = std::env::var_os("DRM_TEST_MIGRATION_MARKER") {
        std::fs::write(marker, format!("{version}\n")).expect("migration fault marker");
    }
    std::thread::sleep(Duration::from_secs(30));
}

pub(crate) fn open(path: PathBuf) -> StorageResult<Connection> {
    let mut db = Connection::open(path)?;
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
            return Err(StorageError::Incompatible);
        }
        tx.execute_batch(SCHEMA)?;
        tx.execute("INSERT INTO schema_migrations VALUES(1,?1)", [SCHEMA])?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
    } else if (1..=3).contains(&version) && app == APPLICATION_ID {
        let definition: String = tx.query_row(
            "SELECT definition FROM schema_migrations WHERE version=1",
            [],
            |r| r.get(0),
        )?;
        if definition != SCHEMA {
            return Err(StorageError::Incompatible);
        }
        let check: String = tx.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if check != "ok" {
            return Err(StorageError::Incompatible);
        }
    } else {
        return Err(StorageError::Incompatible);
    }
    if version < 2 {
        tx.execute_batch(HISTORY_INDEX)?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES(2,?1)",
            [HISTORY_INDEX],
        )?;
        tx.pragma_update(None, "user_version", 2)?;
        #[cfg(test)]
        migration_fault_point(2);
    } else {
        let definition: String = tx.query_row(
            "SELECT definition FROM schema_migrations WHERE version=2",
            [],
            |r| r.get(0),
        )?;
        if definition != HISTORY_INDEX {
            return Err(StorageError::Incompatible);
        }
    }
    if version < 3 {
        tx.execute_batch(OWNERSHIP_V3)?;
        tx.execute("INSERT INTO schema_migrations VALUES(3,?1)", [OWNERSHIP_V3])?;
        tx.pragma_update(None, "user_version", 3)?;
        #[cfg(test)]
        migration_fault_point(3);
    } else {
        let definition: String = tx.query_row(
            "SELECT definition FROM schema_migrations WHERE version=3",
            [],
            |r| r.get(0),
        )?;
        if definition != OWNERSHIP_V3 {
            return Err(StorageError::Incompatible);
        }
    }
    tx.commit()?;
    Ok(db)
}

pub(crate) fn apply(db: &mut Connection, command: Write) -> StorageResult<Receipt> {
    command.validate()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let result = match command {
        Write::CreateSession { id } => {
            tx.execute("INSERT INTO sessions(id) VALUES(?1)", [id])?;
            Receipt::Committed
        }
        Write::CreateSessionOnce {
            caller_id,
            operation_id,
            id,
        } => {
            let fingerprint = format!("session.create:{id}");
            let existing: Option<(String, String)> = tx.query_row(
                "SELECT fingerprint,state FROM operations WHERE caller_id=?1 AND operation_id=?2",
                params![caller_id, operation_id], |r| Ok((r.get(0)?, r.get(1)?))
            ).optional()?;
            match existing {
                Some((old, state)) if old == fingerprint && state == "succeeded" => {
                    let owned: bool = tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sessions WHERE id=?1 AND owner_id=?2)",
                        params![id, caller_id],
                        |r| r.get(0),
                    )?;
                    if !owned {
                        return Err(StorageError::AccessDenied);
                    }
                    Receipt::ExistingOperation { state }
                }
                Some(_) => return Err(StorageError::Conflict),
                None => {
                    tx.execute(
                        "INSERT INTO sessions(id,owner_id) VALUES(?1,?2)",
                        params![id, caller_id],
                    )?;
                    tx.execute(
                        "INSERT INTO operations VALUES(?1,?2,?3,'succeeded')",
                        params![caller_id, operation_id, fingerprint],
                    )?;
                    Receipt::Committed
                }
            }
        }
        Write::StartGeneration { .. } => return Err(StorageError::AccessDenied),
        Write::StartGenerationForOwner {
            caller_id,
            id,
            session_id,
            prompt,
            snapshot,
        } => {
            let owned: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM sessions WHERE id=?1 AND owner_id=?2)",
                params![session_id, caller_id],
                |r| r.get(0),
            )?;
            if !owned {
                return Err(StorageError::AccessDenied);
            }
            tx.execute("INSERT INTO generations(id,session_id,prompt,snapshot,state) VALUES(?1,?2,?3,?4,'created')",
                params![id,session_id,prompt,snapshot])?;
            Receipt::Committed
        }
        Write::Checkpoint {
            generation_id,
            seq,
            text,
        } => {
            let (last, bytes, state): (String, u64, String) = tx
                .query_row(
                    "SELECT persisted_seq,bytes_written,state FROM generations WHERE id=?1",
                    [&generation_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?
                .ok_or(StorageError::Missing)?;
            let previous: Sequence = last.parse().map_err(|_| StorageError::Incompatible)?;
            if state != "created" && state != "streaming" {
                return Err(StorageError::Conflict);
            }
            if previous.checked_next() != Some(seq) {
                return Err(StorageError::Conflict);
            }
            let total = bytes
                .checked_add(text.len() as u64)
                .filter(|n| *n <= MAX_OUTPUT)
                .ok_or(StorageError::Limit)?;
            let seq = seq.to_string();
            tx.execute(
                "INSERT INTO checkpoints VALUES(?1,?2,?3)",
                params![generation_id, seq, text],
            )?;
            tx.execute("UPDATE generations SET persisted_seq=?1,bytes_written=?2,state='streaming' WHERE id=?3",
                params![seq,total,generation_id])?;
            Receipt::Committed
        }
        Write::Finish {
            generation_id,
            status,
        } => {
            if tx.execute(
                "UPDATE generations SET state=?1 WHERE id=?2 AND state IN ('created','streaming')",
                params![status.as_str(), generation_id],
            )? != 1
            {
                return Err(StorageError::Conflict);
            }
            Receipt::Committed
        }
        Write::ReserveOperation {
            caller_id,
            operation_id,
            fingerprint,
        } => {
            let existing: Option<(String,String)> = tx.query_row(
                "SELECT fingerprint,state FROM operations WHERE caller_id=?1 AND operation_id=?2",
                params![caller_id,operation_id], |r| Ok((r.get(0)?,r.get(1)?))).optional()?;
            match existing {
                Some((old, state)) if old == fingerprint => Receipt::ExistingOperation { state },
                Some(_) => return Err(StorageError::Conflict),
                None => {
                    tx.execute(
                        "INSERT INTO operations VALUES(?1,?2,?3,'accepted')",
                        params![caller_id, operation_id, fingerprint],
                    )?;
                    Receipt::Committed
                }
            }
        }
    };
    tx.commit()?;
    Ok(result)
}

pub(crate) fn read_generation_in_tx(
    tx: &rusqlite::Transaction,
    caller_id: &str,
    id: &str,
) -> StorageResult<GenerationRecord> {
    // Check ownership on the same SQLite snapshot as the generation read.
    // Unknown, foreign, and pre-v3 unowned records are never disclosed.
    let owned: i64 = tx.query_row(
        "SELECT count(*) FROM generations g JOIN sessions s ON s.id=g.session_id
         WHERE g.id=?1 AND s.owner_id=?2",
        params![id, caller_id],
        |r| r.get(0),
    )?;
    if owned != 1 {
        return Err(StorageError::AccessDenied);
    }
    let (session_id, prompt, snapshot, state, last, bytes): (
        String,
        Option<String>,
        Option<String>,
        String,
        String,
        u64,
    ) = tx
        .query_row(
            "SELECT session_id, CASE WHEN length(CAST(prompt AS BLOB))<=?2 THEN prompt END,
             CASE WHEN length(CAST(snapshot AS BLOB))<=?2 THEN snapshot END,
             state,persisted_seq,bytes_written FROM generations WHERE id=?1",
            params![id, MAX_FIELD as u64],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?
        .ok_or(StorageError::Missing)?;
    let persisted_seq: Sequence = last.parse().map_err(|_| StorageError::Incompatible)?;
    if bytes > MAX_OUTPUT || persisted_seq.get() > MAX_CHECKPOINTS {
        return Err(StorageError::Limit);
    }
    let prompt = prompt.ok_or(StorageError::Limit)?;
    let snapshot = snapshot.ok_or(StorageError::Limit)?;
    let state: GenerationState = state.parse().map_err(|_| StorageError::Incompatible)?;
    let mut text = String::new();
    let mut seen = Sequence::ZERO;
    {
        let mut statement = tx.prepare(
            "SELECT seq,CASE WHEN length(CAST(text AS BLOB))<=?2 THEN text END
             FROM checkpoints WHERE generation_id=?1 ORDER BY length(seq),seq",
        )?;
        let mut rows = statement.query(params![id, MAX_FIELD as u64])?;
        while let Some(row) = rows.next()? {
            let raw: String = row.get(0)?;
            let seq: Sequence = raw.parse().map_err(|_| StorageError::Incompatible)?;
            let fragment: String = row
                .get::<_, Option<String>>(1)?
                .ok_or(StorageError::Limit)?;
            if seen.checked_next() != Some(seq) || seq > persisted_seq || fragment.is_empty() {
                return Err(StorageError::Incompatible);
            }
            if text
                .len()
                .checked_add(fragment.len())
                .is_none_or(|n| n as u64 > MAX_OUTPUT)
            {
                return Err(StorageError::Limit);
            }
            text.push_str(&fragment);
            seen = seq;
        }
    }
    if seen != persisted_seq || text.len() as u64 != bytes {
        return Err(StorageError::Incompatible);
    }
    Ok(GenerationRecord {
        id: id.to_owned(),
        session_id,
        prompt,
        snapshot,
        persisted_seq,
        text,
        state,
    })
}

pub(crate) fn read_generation(
    db: &mut Connection,
    caller_id: &str,
    id: String,
) -> StorageResult<GenerationRecord> {
    if !valid_id(caller_id) || !valid_id(&id) {
        return Err(StorageError::InvalidInput);
    }
    let tx = db.transaction()?;
    let record = read_generation_in_tx(&tx, caller_id, &id)?;
    tx.commit()?;
    Ok(record)
}

pub(crate) fn read_generations_batch(
    db: &mut Connection,
    caller_id: &str,
    ids: &[String],
) -> StorageResult<Vec<GenerationRecord>> {
    if !valid_id(caller_id)
        || ids.is_empty()
        || ids.len() > MAX_BATCH_GENERATIONS
        || !ids.iter().all(|id| valid_id(id))
    {
        return Err(StorageError::InvalidInput);
    }
    let tx = db.transaction()?;
    let mut records = Vec::with_capacity(ids.len());
    for id in ids {
        records.push(read_generation_in_tx(&tx, caller_id, id)?);
    }
    tx.commit()?;
    Ok(records)
}

pub(crate) fn list_sessions(db: &mut Connection, caller_id: &str) -> StorageResult<Vec<String>> {
    if !valid_id(caller_id) {
        return Err(StorageError::InvalidInput);
    }
    let tx = db.transaction()?;
    let mut sessions = Vec::new();
    {
        let mut statement =
            tx.prepare("SELECT id FROM sessions WHERE owner_id=?1 ORDER BY id LIMIT 1024")?;
        let mut rows = statement.query([caller_id])?;
        while let Some(row) = rows.next()? {
            sessions.push(row.get(0)?);
        }
    }
    tx.commit()?;
    Ok(sessions)
}

pub(crate) fn read_history(
    db: &mut Connection,
    caller_id: &str,
    session_id: String,
    limit: u32,
    after: Option<&str>,
) -> StorageResult<Vec<HistoryEntry>> {
    if !valid_id(caller_id) || !valid_id(&session_id) || !(1..=MAX_HISTORY).contains(&limit) {
        return Err(StorageError::InvalidInput);
    }
    let tx = db.transaction()?;
    let owned: i64 = tx.query_row(
        "SELECT count(*) FROM sessions WHERE id=?1 AND owner_id=?2",
        params![session_id, caller_id],
        |r| r.get(0),
    )?;
    if owned != 1 {
        return Err(StorageError::AccessDenied);
    }
    let after_row: i64 = match after {
        Some(id) => tx
            .query_row(
                "SELECT rowid FROM generations WHERE id=?1 AND session_id=?2 AND EXISTS (SELECT 1 FROM sessions WHERE id=?2 AND owner_id=?3)",
                params![id, session_id, caller_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StorageError::Missing)?,
        None => 0,
    };
    let mut entries = Vec::new();
    {
        let mut statement = tx.prepare(
            "SELECT id,state,persisted_seq,bytes_written FROM generations
             WHERE session_id=?1 AND rowid>?3 ORDER BY rowid LIMIT ?2",
        )?;
        let mut rows = statement.query(params![session_id, limit as i64, after_row])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let state: GenerationState = row
                .get::<_, String>(1)?
                .parse()
                .map_err(|_| StorageError::Incompatible)?;
            let persisted_seq: Sequence = row
                .get::<_, String>(2)?
                .parse()
                .map_err(|_| StorageError::Incompatible)?;
            let bytes_written: u64 = row.get(3)?;
            if persisted_seq.get() > MAX_CHECKPOINTS || bytes_written > MAX_OUTPUT {
                return Err(StorageError::Limit);
            }
            entries.push(HistoryEntry {
                generation_id: id,
                state,
                persisted_seq,
                bytes_written,
            });
        }
    }
    tx.commit()?;
    Ok(entries)
}
