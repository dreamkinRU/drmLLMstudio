//! Bounded SQLite worker; one connection owns writes. Candidate, not a complete domain schema.
#![forbid(unsafe_code)]
use drm_contracts::Sequence;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SCHEMA: &str = include_str!("schema.sql");
const MAX_FIELD: usize = 1024 * 1024;
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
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
}
impl From<rusqlite::Error> for StorageError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}
pub type StorageResult<T> = Result<T, StorageError>;

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128
}
fn valid_text(text: &str) -> bool {
    text.len() <= MAX_FIELD
}

#[derive(Debug)]
pub enum Write {
    CreateSession {
        id: String,
    },
    StartGeneration {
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
type Envelope = (Write, SyncSender<StorageResult<Receipt>>);

impl Write {
    fn validate(&self) -> StorageResult<()> {
        let valid = match self {
            Self::CreateSession { id } => valid_id(id),
            Self::StartGeneration {
                id,
                session_id,
                prompt,
                snapshot,
            } => valid_id(id) && valid_id(session_id) && valid_text(prompt) && valid_text(snapshot),
            Self::Checkpoint {
                generation_id,
                seq,
                text,
            } => valid_id(generation_id) && *seq != Sequence::ZERO && valid_text(text),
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
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let app: i64 = db.pragma_query_value(None, "application_id", |r| r.get(0))?;
    if version == 0 && app == 0 {
        let count: i64 = db.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )?;
        if count != 0 {
            return Err(StorageError::Incompatible);
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Recheck identity after acquiring write lock.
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
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
    } else if version == 1 && app == APPLICATION_ID {
        let definition: String = db.query_row(
            "SELECT definition FROM schema_migrations WHERE version=1",
            [],
            |r| r.get(0),
        )?;
        if definition != SCHEMA {
            return Err(StorageError::Incompatible);
        }
        let check: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if check != "ok" {
            return Err(StorageError::Incompatible);
        }
    } else {
        return Err(StorageError::Incompatible);
    }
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
        Write::StartGeneration {
            id,
            session_id,
            prompt,
            snapshot,
        } => {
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
                    while let Ok((command, reply)) = receiver.recv() {
                        let _ = reply.send(apply(&mut db, command));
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
            .try_send((command, reply))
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
        apply(db, Write::CreateSession { id: "s".into() }).unwrap();
        apply(
            db,
            Write::StartGeneration {
                id: "g".into(),
                session_id: "s".into(),
                prompt: "hello".into(),
                snapshot: "{} test".into(),
            },
        )
        .unwrap();
    }
    #[test]
    fn foreign_key_and_transaction() {
        let mut db = db();
        assert!(apply(
            &mut db,
            Write::StartGeneration {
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
            .submit(Write::CreateSession { id: "s".into() })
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
}
