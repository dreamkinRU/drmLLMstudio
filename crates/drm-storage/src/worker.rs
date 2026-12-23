use crate::db::{
    apply, list_sessions, open, read_generation, read_generations_batch, read_history,
};
use crate::types::{
    valid_id, GenerationRecord, HistoryEntry, Receipt, StorageError, StorageResult, Write,
    MAX_BATCH_GENERATIONS, MAX_HISTORY,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};

const QUEUE_LIMIT: usize = 32;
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
    ReadGenerationsBatch {
        caller_id: String,
        ids: Vec<String>,
        reply: SyncSender<StorageResult<Vec<GenerationRecord>>>,
    },
    ReadHistory {
        caller_id: String,
        session_id: String,
        limit: u32,
        after: Option<String>,
        reply: SyncSender<StorageResult<Vec<HistoryEntry>>>,
    },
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
                            Envelope::ReadGenerationsBatch {
                                caller_id,
                                ids,
                                reply,
                            } => {
                                let _ =
                                    reply.send(read_generations_batch(&mut db, &caller_id, &ids));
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

    /// Batch read of multiple owned generation records in a single storage
    /// round-trip and a single SQLite snapshot. Fail-closed: any foreign,
    /// missing, or invalid id rejects the entire batch. Bounded by
    /// MAX_BATCH_GENERATIONS.
    pub fn query_generations_batch_owned(
        &self,
        caller_id: String,
        ids: Vec<String>,
    ) -> StorageResult<Receiver<StorageResult<Vec<GenerationRecord>>>> {
        if !valid_id(&caller_id)
            || ids.is_empty()
            || ids.len() > MAX_BATCH_GENERATIONS
            || !ids.iter().all(|id| valid_id(id))
        {
            return Err(StorageError::InvalidInput);
        }
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .as_ref()
            .ok_or(StorageError::Closed)?
            .try_send(Envelope::ReadGenerationsBatch {
                caller_id,
                ids,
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
