//! Trusted-host generation coordinator. A delta becomes visible only after its
//! SQLite checkpoint receipt. No model launch, external IPC or policy grant here.
use drm_contracts::{
    dto::{Delta, Snapshot},
    GenerationState, Sequence,
};
use drm_storage::{Receipt, StorageError, StorageWorker, Terminal, Write};

use std::sync::Arc;

enum ChatStorage<'a> {
    Borrowed(&'a StorageWorker),
    Owned(Arc<StorageWorker>),
}

impl ChatStorage<'_> {
    fn worker(&self) -> &StorageWorker {
        match self {
            Self::Borrowed(worker) => worker,
            Self::Owned(worker) => worker.as_ref(),
        }
    }
}

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_DELTA_BYTES: usize = 64 * 1024;
const MAX_SEQUENCE: u64 = 65_536;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChatError {
    Identity,
    Sequence,
    Limit,
    Terminal,
    Storage(StorageError),
    /// Checkpoint committed, but terminal write has not yet entered the queue.
    TerminalWritePending,
    Unresolved,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control)
}

fn commit(storage: &StorageWorker, write: Write) -> Result<(), ChatError> {
    let receipt = storage
        .submit(write)
        .map_err(ChatError::Storage)?
        .recv()
        .map_err(|_| ChatError::Unresolved)?
        .map_err(ChatError::Storage)?;
    if receipt != Receipt::Committed {
        return Err(ChatError::Unresolved);
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Pending {
    through: Sequence,
    state: GenerationState,
    storage: Terminal,
}

/// One coordinator per authenticated worker generation/epoch. This is a
/// synchronous trusted-host path; call off the UI thread. A storage error
/// seals the object, so it cannot invent a success or retry an uncertain write.
pub struct DurableChat<'a> {
    storage: ChatStorage<'a>,
    id: String,
    epoch: String,
    through: Sequence,
    text: String,
    state: GenerationState,
    pending: Option<Pending>,
    sealed: bool,
    uncertain: bool,
}

impl<'a> DurableChat<'a> {
    /// Caller supplies a unique generation ID, an existing session, a new
    /// stream epoch and immutable profile snapshot after policy authorization.
    pub fn start(
        storage: &'a StorageWorker,
        id: String,
        session: String,
        epoch: String,
        prompt: String,
        profile_snapshot: String,
    ) -> Result<Self, ChatError> {
        Self::start_with_storage(
            ChatStorage::Borrowed(storage),
            None,
            id,
            session,
            epoch,
            prompt,
            profile_snapshot,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn start_with_storage(
        storage: ChatStorage<'a>,
        caller: Option<String>,
        id: String,
        session: String,
        epoch: String,
        prompt: String,
        profile_snapshot: String,
    ) -> Result<Self, ChatError> {
        if !valid_id(&id) || !valid_id(&session) || !valid_id(&epoch) {
            return Err(ChatError::Identity);
        }
        if prompt.is_empty() || prompt.len() > 128 * 1024 || profile_snapshot.is_empty() {
            return Err(ChatError::Limit);
        }
        commit(
            storage.worker(),
            match caller {
                Some(caller_id) => Write::StartGenerationForOwner {
                    caller_id,
                    id: id.clone(),
                    session_id: session,
                    prompt,
                    snapshot: profile_snapshot,
                },
                None => Write::StartGeneration {
                    id: id.clone(),
                    session_id: session,
                    prompt,
                    snapshot: profile_snapshot,
                },
            },
        )?;
        Ok(Self {
            storage,
            id,
            epoch,
            through: Sequence::ZERO,
            text: String::new(),
            state: GenerationState::Created,
            pending: None,
            sealed: false,
            uncertain: false,
        })
    }

    fn require_open(&self) -> Result<(), ChatError> {
        if self.uncertain {
            Err(ChatError::Unresolved)
        } else if self.sealed {
            Err(ChatError::Terminal)
        } else {
            Ok(())
        }
    }

    fn persist(&mut self, write: Write) -> Result<(), ChatError> {
        if let Err(error) = commit(self.storage.worker(), write) {
            self.uncertain = error != ChatError::Storage(StorageError::Busy);
            return Err(error);
        }
        Ok(())
    }

    /// Does not authorize a cancellation or terminate the worker. Caller
    /// sends the actual cancellation separately; terminal outcome comes from
    /// the authenticated worker or verified scope interruption.
    pub fn request_cancel(&mut self) -> Result<bool, ChatError> {
        self.require_open()?;
        if self.pending.is_some() || self.state == GenerationState::Stopping {
            return Ok(false);
        }
        self.state = GenerationState::Stopping;
        Ok(true)
    }

    pub fn accept_delta(&mut self, delta: Delta) -> Result<(), ChatError> {
        self.require_open()?;
        if delta.generation_id != self.id || delta.stream_epoch != self.epoch {
            return Err(ChatError::Identity);
        }
        if self.through.checked_next() != Some(delta.seq) {
            return Err(ChatError::Sequence);
        }
        if self.pending.is_some_and(|p| delta.seq > p.through) {
            return Err(ChatError::Terminal);
        }
        if delta.seq.get() > MAX_SEQUENCE
            || delta.append_utf8.is_empty()
            || delta.append_utf8.len() > MAX_DELTA_BYTES
            || self
                .text
                .len()
                .checked_add(delta.append_utf8.len())
                .is_none_or(|n| n > MAX_BYTES)
        {
            return Err(ChatError::Limit);
        }
        // Reserve memory before the durable effect. The following push will
        // not allocate if the reserve succeeded.
        self.text
            .try_reserve(delta.append_utf8.len())
            .map_err(|_| ChatError::Limit)?;
        self.persist(Write::Checkpoint {
            generation_id: self.id.clone(),
            seq: delta.seq,
            text: delta.append_utf8.clone(),
        })?;
        self.text.push_str(&delta.append_utf8);
        self.through = delta.seq;
        if self.state == GenerationState::Created {
            self.state = GenerationState::Streaming;
        }
        self.retry_terminal()
    }

    /// Independent control channel may finish before the text channel. Never
    /// publish a terminal state until all declared text is durably committed.
    pub fn accept_terminal(
        &mut self,
        generation: &str,
        epoch: &str,
        through: Sequence,
        state: GenerationState,
    ) -> Result<(), ChatError> {
        self.require_open()?;
        if generation != self.id || epoch != self.epoch {
            return Err(ChatError::Identity);
        }
        if self.pending.is_some() || through < self.through || through.get() > MAX_SEQUENCE {
            return Err(ChatError::Terminal);
        }
        let storage = match state {
            GenerationState::Completed => Terminal::Completed,
            GenerationState::Cancelled => Terminal::Cancelled,
            GenerationState::Failed => Terminal::Failed,
            _ => return Err(ChatError::Terminal),
        };
        self.pending = Some(Pending {
            through,
            state,
            storage,
        });
        self.retry_terminal()
    }

    /// Retry this operation after TerminalWritePending, without replaying text.
    pub fn retry_terminal(&mut self) -> Result<(), ChatError> {
        self.require_open()?;
        if let Some(pending) = self.pending {
            if pending.through == self.through {
                self.persist(Write::Finish {
                    generation_id: self.id.clone(),
                    status: pending.storage,
                })
                .map_err(|error| match error {
                    ChatError::Storage(StorageError::Busy) => ChatError::TerminalWritePending,
                    other => other,
                })?;
                self.state = pending.state;
                self.sealed = true;
            }
        }
        Ok(())
    }

    /// Only call after actual loss/exit of the owned worker scope is observed
    /// and after draining available frames. Keeps the committed prefix.
    pub fn interrupt_after_scope_exit(&mut self) -> Result<(), ChatError> {
        self.require_open()?;
        // A drained terminal can still be waiting for admission to the storage queue.
        if self.pending.is_some_and(|p| p.through == self.through) {
            return self.retry_terminal();
        }
        self.persist(Write::Finish {
            generation_id: self.id.clone(),
            status: Terminal::Interrupted,
        })?;
        self.state = GenerationState::Interrupted;
        self.sealed = true;
        Ok(())
    }

    /// Establish a fresh subscription at the authoritative durable snapshot.
    pub fn subscribe(&self) -> Result<Subscription, ChatError> {
        Ok(Subscription {
            view: self.snapshot()?,
        })
    }

    pub fn snapshot(&self) -> Result<Snapshot, ChatError> {
        if self.uncertain {
            return Err(ChatError::Unresolved);
        }
        // A revision is local to this generation/epoch; not a global Core revision.
        let revision = format!("{}:{}", self.through, self.state.as_str());
        Ok(Snapshot {
            generation_id: self.id.clone(),
            stream_epoch: self.epoch.clone(),
            through_seq: self.through,
            persisted_through_seq: self.through,
            text: self.text.clone(),
            status: self.state,
            revision,
        })
    }
}

impl DurableChat<'static> {
    /// Trusted host owns a shared storage handle for the generation lifetime.
    /// The host must drain coordinators before shutting down storage.
    #[allow(clippy::too_many_arguments)]
    pub fn start_for_owner(
        storage: Arc<StorageWorker>,
        caller: String,
        id: String,
        session: String,
        epoch: String,
        prompt: String,
        profile_snapshot: String,
    ) -> Result<Self, ChatError> {
        Self::start_with_storage(ChatStorage::Owned(storage), Some(caller), id, session, epoch, prompt, profile_snapshot)
    }

    pub fn start_owned(
        storage: Arc<StorageWorker>,
        id: String,
        session: String,
        epoch: String,
        prompt: String,
        profile_snapshot: String,
    ) -> Result<Self, ChatError> {
        Self::start_with_storage(
            ChatStorage::Owned(storage),
            None,
            id,
            session,
            epoch,
            prompt,
            profile_snapshot,
        )
    }
}

/// Subscriber projection. Only a new authoritative subscription can switch epochs.
pub struct Subscription {
    view: Snapshot,
}

impl Subscription {
    pub fn view(&self) -> &Snapshot {
        &self.view
    }

    /// Consume a checkpointed delta. Obsolete deliveries and duplicates have no effect.
    pub fn observe(&mut self, delta: &Delta) -> Result<(), ChatError> {
        if delta.generation_id != self.view.generation_id
            || delta.stream_epoch != self.view.stream_epoch
        {
            return Ok(());
        }
        match drm_contracts::classify_delta(self.view.through_seq, delta.seq)
            .map_err(|_| ChatError::Sequence)?
        {
            drm_contracts::DeltaDisposition::Duplicate => return Ok(()),
            drm_contracts::DeltaDisposition::ResyncRequired => return Err(ChatError::Sequence),
            drm_contracts::DeltaDisposition::Append => {}
        }
        if !matches!(
            self.view.status,
            GenerationState::Created | GenerationState::Streaming | GenerationState::Stopping
        ) {
            return Err(ChatError::Terminal);
        }
        if delta.append_utf8.is_empty()
            || delta.append_utf8.len() > MAX_DELTA_BYTES
            || delta.seq.get() > MAX_SEQUENCE
            || self.view.text.len().saturating_add(delta.append_utf8.len()) > MAX_BYTES
        {
            return Err(ChatError::Limit);
        }
        self.view.text.push_str(&delta.append_utf8);
        self.view.through_seq = delta.seq;
        self.view.persisted_through_seq = delta.seq;
        if self.view.status == GenerationState::Created {
            self.view.status = GenerationState::Streaming;
        }
        self.view.revision = format!("{}:{}", delta.seq, self.view.status.as_str());
        Ok(())
    }
}
