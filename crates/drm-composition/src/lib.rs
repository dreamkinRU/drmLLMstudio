//! Typed composition candidate. Explicit activation only; no external IPC gateway.
#![forbid(unsafe_code)]
use drm_contracts::dto::{CancelGenerationResult, Command, OperationRequest, PerformanceSnapshot};
use drm_policy::{
    Action, Authorization, ChallengeId, Decision, Grant, PolicyEngine, PolicyError, Scope,
};
use drm_resources::{Budget, Reservation, ResourceGovernor, Snapshot};
use drm_runtime::{
    worker::{WorkerEvent, WorkerId, WorkerSupervisor},
    Runtime, RuntimeState, RuntimeStatus,
};
use drm_storage::{GenerationRecord, HistoryEntry, Receipt, StorageError, StorageWorker, Write};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoreError {
    Configuration,
    Lifecycle,
    Storage,
    StorageFailure(StorageError),
    WorkersActive,
    Resources,
    Policy(PolicyError),
    Unsupported,
    Chat(durable_chat::ChatError),
}

#[derive(Debug)]
pub enum CoreResult {
    Status(RuntimeStatus),
    Hardware(Box<drm_platform::HardwarePassport>),
    Performance(Box<PerformanceSnapshot>),
    SessionCreated { session_id: String, replay: bool },
    HistoricalGeneration(Box<GenerationRecord>),
    History(Vec<HistoryEntry>),
    Cancellation(CancelGenerationResult),
}

#[derive(Debug)]
pub enum CoreReply {
    Completed(CoreResult),
    ConfirmationRequired(ChallengeId),
    Rejected,
}

/// Map a durable storage record into the shared adapter DTO (contract v0.1).
/// Trusted composition-root boundary: call only after Core ownership checks pass.
pub fn history_record_dto(record: &GenerationRecord) -> drm_contracts::dto::HistoryRecord {
    drm_contracts::dto::HistoryRecord {
        generation_id: record.id.clone(),
        session_id: record.session_id.clone(),
        prompt: record.prompt.clone(),
        text: record.text.clone(),
        state: record.state,
        persisted_seq: record.persisted_seq,
    }
}

pub struct Core {
    runtime: Runtime,
    storage: Option<Arc<StorageWorker>>,
    policy: PolicyEngine,
    resources: Arc<ResourceGovernor>,
    workers: WorkerSupervisor<Arc<Reservation>>,
    revision: u64,
    generations: BTreeMap<String, ActiveGeneration>,
    llm_quarantine: Vec<llm_session::Coordinator<Arc<Reservation>, std::process::Child>>,
    llm_retry_after: Option<Instant>,
    performance: PerformanceSnapshot,
}
/// Resolved by the trusted host, never from IPC resource estimates.
pub struct GenerationLaunch {
    pub generation_id: String,
    pub epoch: String,
    pub instance_id: String,
    pub profile_id: String,
    pub profile_snapshot: String,
    pub resources: drm_resources::Request,
}

/// Local CPU Product First coordinator. The host chooses the model and owns
/// the process; this is not an AppContainer or release-trust assertion.
pub struct LocalChat {
    chat: durable_chat::DurableChat<'static>,
    generation: String,
    epoch: String,
    through: drm_contracts::Sequence,
}

impl LocalChat {
    /// Each published fragment has already been committed to SQLite.
    pub fn append(&mut self, fragment: &str) -> Result<drm_contracts::dto::Snapshot, CoreError> {
        let next = self.through.checked_next().ok_or(CoreError::Lifecycle)?;
        self.chat
            .accept_delta(drm_contracts::dto::Delta {
                generation_id: self.generation.clone(),
                stream_epoch: self.epoch.clone(),
                seq: next,
                append_utf8: fragment.to_owned(),
            })
            .map_err(CoreError::Chat)?;
        self.through = next;
        self.chat.snapshot().map_err(CoreError::Chat)
    }

    /// May only be called after the host has reaped the local worker process.
    pub fn finish(&mut self, state: drm_contracts::GenerationState) -> Result<(), CoreError> {
        self.chat
            .accept_terminal(&self.generation, &self.epoch, self.through, state)
            .map_err(CoreError::Chat)
    }

    /// Local resident mode only: the owning desktop receives an ordered
    /// terminal with an exact committed watermark after the worker has dropped
    /// the request context. Unlike the protected path, the idle local process
    /// may retain model weights. On any failure or cancellation the host must
    /// reap the child and use finish(), not this success-only entry point.
    pub fn finish_resident_turn(&mut self) -> Result<(), CoreError> {
        self.chat
            .accept_terminal(
                &self.generation,
                &self.epoch,
                self.through,
                drm_contracts::GenerationState::Completed,
            )
            .map_err(CoreError::Chat)
    }

    pub fn interrupt_after_scope_exit(&mut self) -> Result<(), CoreError> {
        self.chat
            .interrupt_after_scope_exit()
            .map_err(CoreError::Chat)
    }
}

struct DrmfTransport {
    wire_id: u64,
    epoch: String,
    incoming: drm_llm::protocol::IncomingChannels,
    outgoing: drm_llm::protocol::OutgoingControl,
    gate: drm_llm::protocol::GenerationGate,
    eof: [bool; 2],
}

struct ActiveGeneration {
    chat: durable_chat::DurableChat<'static>,
    _reservation: Arc<Reservation>,
    worker: Option<WorkerId>,
    scope_exited: bool,
    piped: bool,
    drmf: Option<DrmfTransport>,
    drmf_bound: bool,
    drmf_closing: Vec<std::thread::JoinHandle<()>>,
    drmf_closing_writer: Option<drm_llm::protocol::ClosingControl>,
    transport: Option<drm_runtime::transport::PipeTransport>,
    closing_transport: Option<drm_runtime::transport::ClosingTransport>,
}

mod admission;
pub mod durable_chat;
mod generation;
mod lifecycle;
pub mod llm_session;
mod submit;
mod transport;

#[cfg(test)]
mod tests;
