//! Bounded SQLite worker; one connection owns writes. Candidate, not a complete domain schema.
#![forbid(unsafe_code)]
use drm_contracts::{GenerationState, Sequence};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SCHEMA: &str = include_str!("schema.sql");
const HISTORY_INDEX: &str = "CREATE INDEX generations_by_session ON generations(session_id)";
const OWNERSHIP_V3: &str = "ALTER TABLE sessions ADD COLUMN owner_id TEXT";
const MAX_FIELD: usize = 1024 * 1024;
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
const MAX_CHECKPOINTS: u64 = 65536;
const MAX_HISTORY: u32 = 1024;
const QUEUE_LIMIT: usize = 32;
const APPLICATION_ID: i64 = 0x44524d53;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StorageError {
    Busy,
    Closed,
    Database,
    InvalidInput,
    Incompatible,
    Conflict,
    Limit,
    Missing,
    AccessDenied,
}
impl From<rusqlite::Error> for StorageError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}
pub type StorageResult<T> = Result<T, StorageError>;

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control)
}
fn valid_text(text: &str) -> bool {
    text.len() <= MAX_FIELD
}

#[derive(Debug)]
pub enum Write {
    CreateSession {
        id: String,
    },
    /// Local durable effect and replay record committed in one transaction.
    CreateSessionOnce {
        caller_id: String,
        operation_id: String,
        id: String,
    },
    StartGeneration {
        id: String,
        session_id: String,
        prompt: String,
        snapshot: String,
    },
    StartGenerationForOwner {
        caller_id: String,
        id: String,
        session_id: String,
        prompt: String,
        snapshot: String,
    },
    Checkpoint {
        generation_id: String,
        seq: Sequence,
        text: String,
    },
    Finish {
        generation_id: String,
        status: Terminal,
    },
    ReserveOperation {
        caller_id: String,
        operation_id: String,
        fingerprint: String,
    },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Terminal {
    Completed,
    Cancelled,
    Failed,
    Interrupted,
}
impl Terminal {
    fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Receipt {
    Committed,
    ExistingOperation { state: String },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenerationRecord {
    pub id: String,
    pub session_id: String,
    pub prompt: String,
    pub snapshot: String,
    pub persisted_seq: Sequence,
    pub text: String,
    /// Durable historical state; not a claim that a worker is still alive.
    pub state: GenerationState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryEntry {
    pub generation_id: String,
    pub state: GenerationState,
    pub persisted_seq: Sequence,
    pub bytes_written: u64,
}

enum Envelope {
    Write(Write, SyncSender<StorageResult<Receipt>>),
    ListSessions {
        caller_id: String,
        reply: SyncSender<StorageResult<Vec<String>>>,
    },
    ReadGeneration {
        caller_id: String,
        id: String,
        reply: SyncSender<StorageResult<GenerationRecord>>,
    },
    ReadHistory {
        caller_id: String,
        session_id: String,
        limit: u32,
        after: Option<String>,
        reply: SyncSender<StorageResult<Vec<HistoryEntry>>>,
    },
}

impl Write {
    fn validate(&self) -> StorageResult<()> {
        let valid = match self {
            Self::CreateSession { id } => valid_id(id),
            Self::CreateSessionOnce {
                caller_id,
                operation_id,
                id,
            } => valid_id(caller_id) && valid_id(operation_id) && valid_id(id),
            Self::StartGeneration {
                id,
                session_id,
                prompt,
                snapshot,
            } => valid_id(id) && valid_id(session_id) && valid_text(prompt) && valid_text(snapshot),
            Self::StartGenerationForOwner {
                caller_id,
                id,
                session_id,
                prompt,
                snapshot,
            } => {
                valid_id(caller_id)
                    && valid_id(id)
                    && valid_id(session_id)
                    && valid_text(prompt)
                    && valid_text(snapshot)
            }
            Self::Checkpoint {
                generation_id,
                seq,
                text,
            } => {
                valid_id(generation_id)
                    && *seq != Sequence::ZERO
                    && seq.get() <= MAX_CHECKPOINTS
                    && !text.is_empty()
                    && valid_text(text)
            }
            Self::Finish { generation_id, .. } => valid_id(generation_id),
            Self::ReserveOperation {
                caller_id,
                operation_id,
                fingerprint,
            } => valid_id(caller_id) && valid_id(operation_id) && valid_id(fingerprint),
        };
        if valid {
            Ok(())
        } else {
            Err(StorageError::InvalidInput)
        }
    }
}

fn open(path: PathBuf) -> StorageResult<Connection> {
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

fn apply(db: &mut Connection, command: Write) -> StorageResult<Receipt> {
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

fn read_generation(
    db: &mut Connection,
    caller_id: &str,
    id: String,
) -> StorageResult<GenerationRecord> {
    if !valid_id(caller_id) || !valid_id(&id) {
        return Err(StorageError::InvalidInput);
    }
    let tx = db.transaction()?;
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
    tx.commit()?;
    Ok(GenerationRecord {
        id,
        session_id,
        prompt,
        snapshot,
        persisted_seq,
        text,
        state,
    })
}

fn list_sessions(db: &mut Connection, caller_id: &str) -> StorageResult<Vec<String>> {
    if !valid_id(caller_id) {
        return Err(StorageError::InvalidInput);
    }
    let tx = db.transaction()?;
    let mut sessions = Vec::new();
    {
        let mut statement = tx.prepare(
            "SELECT id FROM sessions WHERE owner_id=?1 ORDER BY id LIMIT 1024",
        )?;
        let mut rows = statement.query([caller_id])?;
        while let Some(row) = rows.next()? {
            sessions.push(row.get(0)?);
        }
    }
    tx.commit()?;
    Ok(sessions)
}

fn read_history(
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

pub struct StorageWorker {
    sender: Option<SyncSender<Envelope>>,
    thread: Option<JoinHandle<()>>,
}
impl StorageWorker {
    /// Explicit activation; startup waits for DB initialization. Never call on UI thread.
    pub fn start(path: PathBuf) -> StorageResult<Self> {
        let (sender, receiver) = mpsc::sync_channel::<Envelope>(QUEUE_LIMIT);
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let handle = thread::Builder::new()
            .name("drm-storage".into())
            .spawn(move || match open(path) {
                Ok(mut db) => {
                    if ready_tx.send(Ok(())).is_err() {
                        return;
                    }
                    while let Ok(command) = receiver.recv() {
                        match command {
                            Envelope::Write(write, reply) => {
                                let _ = reply.send(apply(&mut db, write));
                            }
                            Envelope::ListSessions { caller_id, reply } => {
                                let _ = reply.send(list_sessions(&mut db, &caller_id));
                            }
                            Envelope::ReadGeneration {
                                caller_id,
                                id,
                                reply,
                            } => {
                                let _ = reply.send(read_generation(&mut db, &caller_id, id));
                            }
                            Envelope::ReadHistory {
                                caller_id,
                                session_id,
                                limit,
                                after,
                                reply,
                            } => {
                                let _ = reply.send(read_history(
                                    &mut db,
                                    &caller_id,
                                    session_id,
                                    limit,
                                    after.as_deref(),
                                ));
                            }
                        }
                    }
                }
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                }
            })
            .map_err(|_| StorageError::Closed)?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                sender: Some(sender),
                thread: Some(handle),
            }),
            result => {
                let _ = handle.join();
                match result {
                    Ok(Err(error)) => Err(error),
                    _ => Err(StorageError::Closed),
                }
            }
        }
    }

    /// Nonblocking bounded admission. The receiver reports commit, not mere enqueue.
    pub fn submit(&self, command: Write) -> StorageResult<Receiver<StorageResult<Receipt>>> {
        command.validate()?;
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .as_ref()
            .ok_or(StorageError::Closed)?
            .try_send(Envelope::Write(command, reply))
            .map_err(|e| match e {
                TrySendError::Full(_) => StorageError::Busy,
                TrySendError::Disconnected(_) => StorageError::Closed,
            })?;
        Ok(result)
    }

    /// Legacy read entry points are deny-default. A trusted host must supply a
    /// verified principal using the explicitly scoped owned-read variants.
    pub fn query_generation(
        &self,
        _id: String,
    ) -> StorageResult<Receiver<StorageResult<GenerationRecord>>> {
        Err(StorageError::AccessDenied)
    }

    /// Return only sessions associated with the trusted caller in the same DB snapshot.
    pub fn list_sessions_owned(
        &self,
        caller_id: String,
    ) -> StorageResult<Receiver<StorageResult<Vec<String>>>> {
        if !valid_id(&caller_id) {
            return Err(StorageError::InvalidInput);
        }
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .as_ref()
            .ok_or(StorageError::Closed)?
            .try_send(Envelope::ListSessions { caller_id, reply })
            .map_err(|e| match e {
                TrySendError::Full(_) => StorageError::Busy,
                TrySendError::Disconnected(_) => StorageError::Closed,
            })?;
        Ok(result)
    }

    pub fn query_generation_owned(
        &self,
        caller_id: String,
        id: String,
    ) -> StorageResult<Receiver<StorageResult<GenerationRecord>>> {
        if !valid_id(&caller_id) || !valid_id(&id) {
            return Err(StorageError::InvalidInput);
        }
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .as_ref()
            .ok_or(StorageError::Closed)?
            .try_send(Envelope::ReadGeneration {
                caller_id,
                id,
                reply,
            })
            .map_err(|e| match e {
                TrySendError::Full(_) => StorageError::Busy,
                TrySendError::Disconnected(_) => StorageError::Closed,
            })?;
        Ok(result)
    }

    pub fn query_history(
        &self,
        _session_id: String,
        _limit: u32,
    ) -> StorageResult<Receiver<StorageResult<Vec<HistoryEntry>>>> {
        Err(StorageError::AccessDenied)
    }

    pub fn query_history_after(
        &self,
        _session_id: String,
        _limit: u32,
        _after: Option<String>,
    ) -> StorageResult<Receiver<StorageResult<Vec<HistoryEntry>>>> {
        Err(StorageError::AccessDenied)
    }

    pub fn query_history_owned(
        &self,
        caller_id: String,
        session_id: String,
        limit: u32,
    ) -> StorageResult<Receiver<StorageResult<Vec<HistoryEntry>>>> {
        self.query_history_after_owned(caller_id, session_id, limit, None)
    }

    pub fn query_history_after_owned(
        &self,
        caller_id: String,
        session_id: String,
        limit: u32,
        after: Option<String>,
    ) -> StorageResult<Receiver<StorageResult<Vec<HistoryEntry>>>> {
        if !valid_id(&caller_id)
            || !valid_id(&session_id)
            || !(1..=MAX_HISTORY).contains(&limit)
            || after.as_ref().is_some_and(|id| !valid_id(id))
        {
            return Err(StorageError::InvalidInput);
        }
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .as_ref()
            .ok_or(StorageError::Closed)?
            .try_send(Envelope::ReadHistory {
                caller_id,
                session_id,
                limit,
                after,
                reply,
            })
            .map_err(|e| match e {
                TrySendError::Full(_) => StorageError::Busy,
                TrySendError::Disconnected(_) => StorageError::Closed,
            })?;
        Ok(result)
    }

    /// Drain admitted writes, then join. SQLite I/O can block; hard shutdown deadline not claimed.
    pub fn shutdown(mut self) -> StorageResult<()> {
        self.sender.take();
        self.thread
            .take()
            .ok_or(StorageError::Closed)?
            .join()
            .map_err(|_| StorageError::Closed)
    }
}
impl Drop for StorageWorker {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn db() -> Connection {
        open(PathBuf::from(":memory:")).unwrap()
    }
    fn start(db: &mut Connection) {
        apply(
            db,
            Write::CreateSessionOnce {
                caller_id: "alice".into(),
                operation_id: "start-session".into(),
                id: "s".into(),
            },
        )
        .unwrap();
        apply(
            db,
            Write::StartGenerationForOwner {
                caller_id: "alice".into(),
                id: "g".into(),
                session_id: "s".into(),
                prompt: "hello".into(),
                snapshot: "{} test".into(),
            },
        )
        .unwrap();
    }
    #[test]
    fn generation_write_requires_owner() {
        let mut db = db();
        start(&mut db);
        for caller in ["bob", "alice"] {
            let result = apply(
                &mut db,
                Write::StartGenerationForOwner {
                    caller_id: caller.into(),
                    id: "new-generation".into(),
                    session_id: "s".into(),
                    prompt: "p".into(),
                    snapshot: "{}".into(),
                },
            );
            if caller == "bob" {
                assert!(matches!(result, Err(StorageError::AccessDenied)));
            } else {
                assert!(result.is_ok());
            }
        }
    }

    #[test]
    fn ownership_is_atomic_and_legacy_is_not_claimed() {
        let mut db = db();
        apply(
            &mut db,
            Write::CreateSession {
                id: "legacy".into(),
            },
        )
        .unwrap();
        let create = |caller: &str, id: &str| Write::CreateSessionOnce {
            caller_id: caller.into(),
            operation_id: "op".into(),
            id: id.into(),
        };
        assert_eq!(
            apply(&mut db, create("alice", "owned")),
            Ok(Receipt::Committed)
        );
        assert!(apply(&mut db, create("bob", "owned")).is_err());
        assert!(apply(&mut db, create("bob", "legacy")).is_err());
        let owner = |id: &str| -> Option<String> {
            db.query_row("SELECT owner_id FROM sessions WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .unwrap()
        };
        assert_eq!(owner("owned").as_deref(), Some("alice"));
        assert_eq!(owner("legacy"), None);
        let count: i64 = db
            .query_row(
                "SELECT count(*) FROM operations WHERE caller_id='bob'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }
    #[test]
    fn owned_reads_deny_foreign_legacy_missing_and_cross_session_cursor() {
        let mut db = db();
        let create = |id: &str, owner: &str| Write::CreateSessionOnce {
            caller_id: owner.into(),
            operation_id: format!("create-{id}"),
            id: id.into(),
        };
        apply(&mut db, create("alice-s", "alice")).unwrap();
        apply(&mut db, create("bob-s", "bob")).unwrap();
        apply(
            &mut db,
            Write::CreateSession {
                id: "legacy".into(),
            },
        )
        .unwrap();
        for (generation, session) in [("alice-g", "alice-s"), ("bob-g", "bob-s")] {
            apply(
                &mut db,
                Write::StartGenerationForOwner {
                    caller_id: if session == "bob-s" { "bob" } else { "alice" }.into(),
                    id: generation.into(),
                    session_id: session.into(),
                    prompt: "sensitive".into(),
                    snapshot: "{}".into(),
                },
            )
            .unwrap();
        }
        assert_eq!(
            read_history(&mut db, "alice", "alice-s".into(), 10, None)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            read_generation(&mut db, "alice", "alice-g".into())
                .unwrap()
                .prompt,
            "sensitive"
        );
        for session in ["bob-s", "legacy", "unknown"] {
            assert_eq!(
                read_history(&mut db, "alice", session.into(), 10, None),
                Err(StorageError::AccessDenied)
            );
        }
        db.execute("INSERT INTO generations(id,session_id,prompt,snapshot,state) VALUES('legacy-g','legacy','legacy','{}','created')", []).unwrap();
        for generation in ["bob-g", "legacy-g", "unknown"] {
            assert_eq!(
                read_generation(&mut db, "alice", generation.into()),
                Err(StorageError::AccessDenied)
            );
        }
        assert_eq!(
            read_history(&mut db, "alice", "alice-s".into(), 10, Some("bob-g")),
            Err(StorageError::Missing)
        );
        assert_eq!(
            read_history(&mut db, "alice", "alice-s".into(), 10, Some("legacy-g")),
            Err(StorageError::Missing)
        );
        assert_eq!(
            read_history(&mut db, "bob", "bob-s".into(), 10, None)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            read_generation(&mut db, "bob", "bob-g".into())
                .unwrap()
                .prompt,
            "sensitive"
        );
    }

    #[test]
    fn obsolete_read_api_is_always_denied() {
        let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
        assert!(matches!(
            worker.query_generation("g".into()),
            Err(StorageError::AccessDenied)
        ));
        assert!(matches!(
            worker.query_history("s".into(), 10),
            Err(StorageError::AccessDenied)
        ));
        assert!(matches!(
            worker.query_history_after("s".into(), 10, None),
            Err(StorageError::AccessDenied)
        ));
        worker.shutdown().unwrap();
    }
    #[test]
    fn foreign_key_and_transaction() {
        let mut db = db();
        assert!(apply(
            &mut db,
            Write::StartGenerationForOwner {
                caller_id: "alice".into(),
                id: "g".into(),
                session_id: "missing".into(),
                prompt: "p".into(),
                snapshot: "s".into()
            }
        )
        .is_err());
        let n: i64 = db
            .query_row("SELECT count(*) FROM generations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }
    #[test]
    fn checkpoint_sequence_and_terminal() {
        let mut db = db();
        start(&mut db);
        let write = |n: &str| Write::Checkpoint {
            generation_id: "g".into(),
            seq: n.parse().unwrap(),
            text: "x".into(),
        };
        assert_eq!(apply(&mut db, write("2")), Err(StorageError::Conflict));
        assert_eq!(apply(&mut db, write("1")), Ok(Receipt::Committed));
        assert_eq!(apply(&mut db, write("1")), Err(StorageError::Conflict));
        apply(
            &mut db,
            Write::Finish {
                generation_id: "g".into(),
                status: Terminal::Cancelled,
            },
        )
        .unwrap();
        assert_eq!(apply(&mut db, write("2")), Err(StorageError::Conflict));
    }
    #[test]
    fn operation_record_deduplicates_metadata_not_external_effect() {
        let mut db = db();
        let write = |f: &str| Write::ReserveOperation {
            caller_id: "c".into(),
            operation_id: "o".into(),
            fingerprint: f.into(),
        };
        assert_eq!(apply(&mut db, write("a")), Ok(Receipt::Committed));
        assert_eq!(
            apply(&mut db, write("a")),
            Ok(Receipt::ExistingOperation {
                state: "accepted".into()
            })
        );
        assert_eq!(apply(&mut db, write("b")), Err(StorageError::Conflict));
    }
    #[test]
    fn worker_returns_committed_receipt() {
        let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
        let result = worker
            .submit(Write::CreateSessionOnce {
                caller_id: "alice".into(),
                operation_id: "session-create".into(),
                id: "s".into(),
            })
            .unwrap();
        assert_eq!(result.recv().unwrap(), Ok(Receipt::Committed));
        worker.shutdown().unwrap();
    }
    #[test]
    fn oversize_rejected_before_enqueue() {
        let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
        assert!(matches!(
            worker.submit(Write::CreateSession {
                id: "a".repeat(129)
            }),
            Err(StorageError::InvalidInput)
        ));
        worker.shutdown().unwrap();
    }
    #[test]
    fn durable_reopen_and_idempotent_local_effect() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("drm-storage-{}-{unique}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Temp(dir.clone());
        let path = dir.join("test.sqlite");
        let worker = StorageWorker::start(path.clone()).unwrap();
        let once = |id: &str| Write::CreateSessionOnce {
            caller_id: "caller".into(),
            operation_id: "op".into(),
            id: id.into(),
        };
        assert_eq!(
            worker.submit(once("s")).unwrap().recv().unwrap(),
            Ok(Receipt::Committed)
        );
        worker
            .submit(Write::StartGenerationForOwner {
                caller_id: "caller".into(),
                id: "g".into(),
                session_id: "s".into(),
                prompt: "hello".into(),
                snapshot: "{} test".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        for n in 1..=12 {
            worker
                .submit(Write::Checkpoint {
                    generation_id: "g".into(),
                    seq: n.to_string().parse().unwrap(),
                    text: n.to_string(),
                })
                .unwrap()
                .recv()
                .unwrap()
                .unwrap();
        }
        worker.shutdown().unwrap();
        let worker = StorageWorker::start(path).unwrap();
        assert_eq!(
            worker.submit(once("s")).unwrap().recv().unwrap(),
            Ok(Receipt::ExistingOperation {
                state: "succeeded".into()
            })
        );
        assert_eq!(
            worker.submit(once("other")).unwrap().recv().unwrap(),
            Err(StorageError::Conflict)
        );
        let record = worker
            .query_generation_owned("caller".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(record.prompt, "hello");
        assert_eq!(record.text, "123456789101112");
        assert_eq!(record.persisted_seq, "12".parse().unwrap());
        assert_eq!(record.state, GenerationState::Streaming); // historical, not live worker state
        worker.shutdown().unwrap();
    }
    #[test]
    fn empty_or_excessive_checkpoint_rejected() {
        let invalid = Write::Checkpoint {
            generation_id: "g".into(),
            seq: "1".parse().unwrap(),
            text: String::new(),
        };
        assert_eq!(invalid.validate(), Err(StorageError::InvalidInput));
        let invalid = Write::Checkpoint {
            generation_id: "g".into(),
            seq: "65537".parse().unwrap(),
            text: "x".into(),
        };
        assert_eq!(invalid.validate(), Err(StorageError::InvalidInput));
    }
    #[test]
    fn migrates_existing_history_and_reads_next_page_by_index() {
        let path =
            std::env::temp_dir().join(format!("drm-history-v1-{}.sqlite3", std::process::id()));
        let mut old = Connection::open(&path).unwrap();
        old.execute_batch(SCHEMA).unwrap();
        old.execute("INSERT INTO schema_migrations VALUES(1,?1)", [SCHEMA])
            .unwrap();
        old.pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        old.pragma_update(None, "user_version", 1).unwrap();
        let tx = old.transaction().unwrap();
        tx.execute_batch("INSERT INTO sessions(id) VALUES('a'),('b')")
            .unwrap();
        for n in 0..101 {
            for session in ["a", "b"] {
                tx.execute("INSERT INTO generations(id,session_id,prompt,snapshot,state) VALUES(?1,?2,'p','s','created')", params![format!("{session}-{n}"),session]).unwrap();
            }
        }
        tx.commit().unwrap();
        drop(old);
        let mut migrated = open(path.clone()).unwrap();
        // Pre-v3 rows remain unowned after migration and cannot be read.
        assert_eq!(
            read_history(&mut migrated, "alice", "a".into(), 100, None),
            Err(StorageError::AccessDenied)
        );
        assert_eq!(
            read_history(&mut migrated, "bob", "b".into(), 100, None),
            Err(StorageError::AccessDenied)
        );
        let owner: Option<String> = migrated
            .query_row("SELECT owner_id FROM sessions WHERE id='a'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(owner, None);
        // Migration grants no owner to existing sessions. An explicitly
        // owned session can still use the indexed pagination path.
        apply(
            &mut migrated,
            Write::CreateSessionOnce {
                caller_id: "alice".into(),
                operation_id: "new-session".into(),
                id: "owned".into(),
            },
        )
        .unwrap();
        for n in 0..101 {
            apply(
                &mut migrated,
                Write::StartGenerationForOwner {
                    caller_id: "alice".into(),
                    id: format!("owned-{n}"),
                    session_id: "owned".into(),
                    prompt: "p".into(),
                    snapshot: "s".into(),
                },
            )
            .unwrap();
        }
        let page = read_history(&mut migrated, "alice", "owned".into(), 100, None).unwrap();
        assert_eq!(page.len(), 100);
        assert_eq!(page[99].generation_id, "owned-99");
        let next = read_history(
            &mut migrated,
            "alice",
            "owned".into(),
            100,
            Some("owned-99"),
        )
        .unwrap();
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].generation_id, "owned-100");
        assert_eq!(
            read_history(&mut migrated, "alice", "owned".into(), 100, Some("b-99")),
            Err(StorageError::Missing)
        );
        let plan:String = migrated.query_row("EXPLAIN QUERY PLAN SELECT id,state,persisted_seq,bytes_written FROM generations WHERE session_id=?1 AND rowid>?3 ORDER BY rowid LIMIT ?2",params!["a",100,0],|r|r.get(3)).unwrap();
        assert!(
            plan.contains("SEARCH") && plan.contains("generations_by_session"),
            "{plan}"
        );
        drop(migrated);
        drop(open(path.clone()).unwrap());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn history_lists_generations_in_order_with_bounds() {
        let mut db = db();
        start(&mut db);
        apply(
            &mut db,
            Write::StartGenerationForOwner {
                caller_id: "alice".into(),
                id: "g2".into(),
                session_id: "s".into(),
                prompt: "second".into(),
                snapshot: "{}".into(),
            },
        )
        .unwrap();
        apply(
            &mut db,
            Write::Checkpoint {
                generation_id: "g".into(),
                seq: "1".parse().unwrap(),
                text: "ab".into(),
            },
        )
        .unwrap();
        apply(
            &mut db,
            Write::Finish {
                generation_id: "g2".into(),
                status: Terminal::Completed,
            },
        )
        .unwrap();
        let entries = read_history(&mut db, "alice", "s".into(), 10, None).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].generation_id, "g");
        assert_eq!(entries[0].state, GenerationState::Streaming);
        assert_eq!(entries[0].persisted_seq, "1".parse().unwrap());
        assert_eq!(entries[0].bytes_written, 2);
        assert_eq!(entries[1].generation_id, "g2");
        assert_eq!(entries[1].state, GenerationState::Completed);
        assert_eq!(entries[1].persisted_seq, Sequence::ZERO);
        assert_eq!(
            read_history(&mut db, "alice", "s".into(), 1, None)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            read_history(&mut db, "alice", "missing".into(), 10, None),
            Err(StorageError::AccessDenied)
        );
        assert_eq!(
            read_history(&mut db, "alice", "s".into(), 0, None),
            Err(StorageError::InvalidInput)
        );
        assert_eq!(
            read_history(&mut db, "alice", "s".into(), MAX_HISTORY + 1, None),
            Err(StorageError::InvalidInput)
        );
    }
    #[test]
    fn storage_rejects_control_characters_in_ids_and_history_cursors() {
        let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
        assert!(matches!(
            worker.submit(Write::CreateSession {
                id: "bad\nname".into()
            }),
            Err(StorageError::InvalidInput)
        ));
        assert!(matches!(
            worker.query_history_after_owned(
                "alice".into(),
                "s".into(),
                10,
                Some("bad\nname".into())
            ),
            Err(StorageError::InvalidInput)
        ));
        assert!(matches!(
            worker.query_generation_owned("alice".into(), "bad\u{0000}id".into()),
            Err(StorageError::InvalidInput)
        ));
        worker.shutdown().unwrap();
    }

    #[test]
    fn worker_query_history_roundtrip() {
        let worker = StorageWorker::start(PathBuf::from(":memory:")).unwrap();
        worker
            .submit(Write::CreateSessionOnce {
                caller_id: "alice".into(),
                operation_id: "session-create".into(),
                id: "s".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        worker
            .submit(Write::StartGenerationForOwner {
                caller_id: "alice".into(),
                id: "g".into(),
                session_id: "s".into(),
                prompt: "p".into(),
                snapshot: "{}".into(),
            })
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        let entries = worker
            .query_history_owned("alice".into(), "s".into(), 100)
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].generation_id, "g");
        let record = worker
            .query_generation_owned("alice".into(), "g".into())
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        assert_eq!(record.prompt, "p");
        assert_eq!(
            worker
                .query_history_owned("bob".into(), "s".into(), 10)
                .unwrap()
                .recv()
                .unwrap(),
            Err(StorageError::AccessDenied)
        );
        assert_eq!(
            worker
                .query_generation_owned("bob".into(), "g".into())
                .unwrap()
                .recv()
                .unwrap(),
            Err(StorageError::AccessDenied)
        );
        assert!(matches!(
            worker.query_history_owned("alice".into(), "s".into(), 0),
            Err(StorageError::InvalidInput)
        ));
        worker.shutdown().unwrap();
    }
}
