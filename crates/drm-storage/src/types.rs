use drm_contracts::{GenerationState, Sequence};

pub(crate) const MAX_FIELD: usize = 1024 * 1024;
pub(crate) const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
pub(crate) const MAX_CHECKPOINTS: u64 = 65536;
pub(crate) const MAX_HISTORY: u32 = 1024;
pub(crate) const MAX_BATCH_GENERATIONS: usize = 128;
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

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control)
}
pub(crate) fn valid_text(text: &str) -> bool {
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
    pub(crate) fn as_str(self) -> &'static str {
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
impl Write {
    pub(crate) fn validate(&self) -> StorageResult<()> {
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
