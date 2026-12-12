//! Typed composition candidate. Explicit activation only; no external IPC gateway.
#![forbid(unsafe_code)]
use drm_contracts::dto::{CancelGenerationResult, Command, OperationRequest};
use drm_policy::{
    Action, Authorization, ChallengeId, Decision, Grant, PolicyEngine, PolicyError, Scope,
};
use drm_resources::{Budget, Reservation, ResourceGovernor, Snapshot};
use drm_runtime::{worker::WorkerSupervisor, Runtime, RuntimeState, RuntimeStatus};
use drm_storage::{GenerationRecord, HistoryEntry, Receipt, StorageError, StorageWorker, Write};
use std::path::PathBuf;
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
}

#[derive(Debug)]
pub enum CoreResult {
    Status(RuntimeStatus),
    Hardware(Box<drm_platform::HardwarePassport>),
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

pub struct Core {
    runtime: Runtime,
    storage: Option<StorageWorker>,
    policy: PolicyEngine,
    resources: ResourceGovernor,
    workers: WorkerSupervisor<Reservation>,
    revision: u64,
}
impl Core {
    /// No disk access, GPU query, external model or process started by construction.
    pub fn new(budget: Budget) -> Result<Self, CoreError> {
        Ok(Self {
            runtime: Runtime::new(),
            storage: None,
            policy: PolicyEngine::new(),
            resources: ResourceGovernor::new(budget).map_err(|_| CoreError::Configuration)?,
            workers: WorkerSupervisor::new(
                Duration::from_secs(30),
                Duration::from_secs(30),
                Duration::from_secs(5),
            )
            .map_err(|_| CoreError::Configuration)?,
            revision: 0,
        })
    }

    fn next_revision(&self) -> Result<u64, CoreError> {
        self.revision.checked_add(1).ok_or(CoreError::Lifecycle)
    }

    pub fn start(&mut self) -> Result<(), CoreError> {
        let next = self.next_revision()?;
        self.runtime.start().map_err(|_| CoreError::Lifecycle)?;
        self.revision = next;
        Ok(())
    }

    pub fn status(&self) -> RuntimeStatus {
        self.runtime.status()
    }

    pub fn storage_active(&self) -> bool {
        self.storage.is_some()
    }

    /// Trusted internal path selection only. No UI command is exposed here.
    pub fn activate_storage(&mut self, path: PathBuf) -> Result<(), CoreError> {
        if self.status().state != RuntimeState::Ready || self.storage.is_some() {
            return Err(CoreError::Lifecycle);
        }
        let next = self.next_revision()?;
        self.storage = Some(StorageWorker::start(path).map_err(|_| CoreError::Storage)?);
        self.revision = next;
        Ok(())
    }

    pub fn hardware_snapshot(&self) -> Result<drm_platform::HardwarePassport, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        Ok(drm_platform::discover())
    }

    pub fn resource_snapshot(&self) -> Result<Snapshot, CoreError> {
        self.resources.snapshot().map_err(|_| CoreError::Resources)
    }

    /// Trusted host configuration, not an externally exposed command.
    pub fn configure_grant(
        &mut self,
        caller: &str,
        action: Action,
        scope: Scope,
        grant: Option<Grant>,
    ) -> Result<(), CoreError> {
        self.policy
            .set_scoped_grant(caller, action, scope, grant)
            .map_err(CoreError::Policy)
    }

    /// Internal host entry point. The future IPC adapter MUST authenticate caller,
    /// bound the deserialized payload and run this synchronous path off UI thread.
    /// No inference, model registration, loading or settings mutation is enabled.
    pub fn submit(
        &mut self,
        caller: &str,
        request: OperationRequest,
    ) -> Result<CoreReply, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        if !matches!(
            request.request,
            Command::GetStatus
                | Command::HardwareSnapshot
                | Command::CreateSession(_)
                | Command::ReadGeneration(_)
                | Command::ReadHistory(_)
                | Command::CancelGeneration(_)
        ) {
            return Err(CoreError::Unsupported);
        }
        let revision = self.revision.to_string();
        match self
            .policy
            .prepare(caller, request, &revision, Instant::now())
            .map_err(CoreError::Policy)?
        {
            Decision::Allowed(auth) => self.execute(caller, auth),
            Decision::ConfirmationRequired(id) => Ok(CoreReply::ConfirmationRequired(id)),
        }
    }

    /// Trusted user-confirmation path; challenge ID is not a bearer credential.
    pub fn confirm(
        &mut self,
        caller: &str,
        challenge: ChallengeId,
        approve: bool,
    ) -> Result<CoreReply, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        let revision = self.revision.to_string();
        match self
            .policy
            .confirm(caller, challenge, approve, &revision, Instant::now())
            .map_err(CoreError::Policy)?
        {
            Some(auth) => self.execute(caller, auth),
            None => Ok(CoreReply::Rejected),
        }
    }

    fn execute(&mut self, caller: &str, auth: Authorization) -> Result<CoreReply, CoreError> {
        let request = auth.request().clone();
        self.policy
            .consume(
                auth,
                caller,
                &request,
                &self.revision.to_string(),
                Instant::now(),
            )
            .map_err(CoreError::Policy)?;
        let result = match request.request {
            Command::GetStatus => CoreResult::Status(self.status()),
            Command::HardwareSnapshot => CoreResult::Hardware(Box::new(self.hardware_snapshot()?)),
            Command::CreateSession(p) => {
                let storage = self.storage.as_ref().ok_or(CoreError::Storage)?;
                let receipt = storage
                    .submit(Write::CreateSessionOnce {
                        caller_id: caller.to_owned(),
                        operation_id: request.operation_id,
                        id: p.session_id.clone(),
                    })
                    .map_err(CoreError::StorageFailure)?
                    .recv()
                    .map_err(|_| CoreError::Storage)?
                    .map_err(CoreError::StorageFailure)?;
                let replay = match receipt {
                    Receipt::Committed => false,
                    Receipt::ExistingOperation { state } if state == "succeeded" => true,
                    _ => return Err(CoreError::Storage),
                };
                CoreResult::SessionCreated {
                    session_id: p.session_id,
                    replay,
                }
            }
            Command::ReadGeneration(p) => {
                let record = self
                    .storage
                    .as_ref()
                    .ok_or(CoreError::Storage)?
                    .query_generation(p.generation_id)
                    .map_err(CoreError::StorageFailure)?
                    .recv()
                    .map_err(|_| CoreError::Storage)?
                    .map_err(CoreError::StorageFailure)?;
                CoreResult::HistoricalGeneration(Box::new(record))
            }
            Command::CancelGeneration(_) => {
                // No authenticated/admitted generation or owned worker is wired
                // to this Core yet. Never report a synthetic cancellation.
                return Err(CoreError::Unsupported);
            }
            Command::ReadHistory(p) => {
                let entries = self
                    .storage
                    .as_ref()
                    .ok_or(CoreError::Storage)?
                    .query_history_after(p.session_id, p.limit, p.after)
                    .map_err(CoreError::StorageFailure)?
                    .recv()
                    .map_err(|_| CoreError::Storage)?
                    .map_err(CoreError::StorageFailure)?;
                CoreResult::History(entries)
            }
            _ => return Err(CoreError::Unsupported),
        };
        Ok(CoreReply::Completed(result))
    }

    /// No destruction of live worker handles during normal shutdown. Storage join is
    /// synchronous and must run off the UI thread; hard I/O timeout not claimed.
    pub fn shutdown(&mut self) -> Result<(), CoreError> {
        if !self.workers.is_empty() {
            return Err(CoreError::WorkersActive);
        }
        let next = self.next_revision()?;
        if let Some(storage) = self.storage.take() {
            storage.shutdown().map_err(|_| CoreError::Storage)?;
        }
        self.runtime.shutdown().map_err(|_| CoreError::Lifecycle)?;
        self.revision = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drm_contracts::dto::{CreateSessionParams, GenerateParams, ReadHistoryParams};
    use std::collections::BTreeMap;

    fn core() -> Core {
        Core::new(Budget {
            ram_bytes: 1024,
            vram_bytes: BTreeMap::new(),
        })
        .unwrap()
    }

    fn request(command: Command) -> OperationRequest {
        OperationRequest {
            contract_version: "0.2".into(),
            operation_id: "op".into(),
            request: command,
        }
    }

    #[test]
    fn boot_does_not_activate_storage_or_model() {
        let mut c = core();
        c.start().unwrap();
        assert!(!c.storage_active());
        assert!(!c.status().model_required);
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        c.shutdown().unwrap();
        assert_eq!(c.status().state, RuntimeState::Stopped);
    }

    #[test]
    fn explicit_storage_lifecycle() {
        let mut c = core();
        assert_eq!(
            c.activate_storage(PathBuf::from(":memory:")),
            Err(CoreError::Lifecycle)
        );
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        assert!(c.storage_active());
        assert_eq!(
            c.activate_storage(PathBuf::from(":memory:")),
            Err(CoreError::Lifecycle)
        );
        c.shutdown().unwrap();
        assert!(!c.storage_active());
    }

    #[test]
    fn policy_and_durable_effect_are_connected() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        let create = || {
            request(Command::CreateSession(CreateSessionParams {
                session_id: "s".into(),
            }))
        };
        assert!(matches!(
            c.submit("a", create()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        c.configure_grant(
            "a",
            Action::CreateSession,
            Scope::Resource("s".into()),
            Some(Grant::Confirm),
        )
        .unwrap();
        let CoreReply::ConfirmationRequired(challenge) = c.submit("a", create()).unwrap() else {
            panic!("expected confirmation")
        };
        assert!(matches!(
            c.confirm("b", challenge, true),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        assert!(matches!(
            c.confirm("a", challenge, true),
            Ok(CoreReply::Completed(CoreResult::SessionCreated {
                replay: false,
                ..
            }))
        ));
        let CoreReply::ConfirmationRequired(challenge) = c.submit("a", create()).unwrap() else {
            panic!("expected confirmation")
        };
        assert!(matches!(
            c.confirm("a", challenge, true),
            Ok(CoreReply::Completed(CoreResult::SessionCreated {
                replay: true,
                ..
            }))
        ));
        c.shutdown().unwrap();
    }

    #[test]
    fn read_history_flows_through_policy_and_storage() {
        let mut c = core();
        c.start().unwrap();
        c.activate_storage(PathBuf::from(":memory:")).unwrap();
        c.configure_grant(
            "a",
            Action::CreateSession,
            Scope::Resource("s".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        c.configure_grant(
            "a",
            Action::ReadHistory,
            Scope::Resource("s".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        let create = || {
            request(Command::CreateSession(CreateSessionParams {
                session_id: "s".into(),
            }))
        };
        assert!(matches!(
            c.submit("a", create()),
            Ok(CoreReply::Completed(CoreResult::SessionCreated { .. }))
        ));
        let history = || {
            request(Command::ReadHistory(ReadHistoryParams {
                session_id: "s".into(),
                limit: 100,
                after: None,
            }))
        };
        assert!(matches!(
            c.submit("b", history()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        assert!(matches!(
            c.submit("a", history()),
            Ok(CoreReply::Completed(CoreResult::History(entries))) if entries.is_empty()
        ));
        let other = || {
            request(Command::ReadHistory(ReadHistoryParams {
                session_id: "other".into(),
                limit: 100,
                after: None,
            }))
        };
        assert!(matches!(
            c.submit("a", other()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        c.shutdown().unwrap();
    }

    #[test]
    fn cancellation_is_authorized_but_unavailable_without_owned_generation() {
        use drm_contracts::dto::{CancelGenerationParams, CancellationOutcome};
        let _ = CancellationOutcome::Requested; // Typed outcome is not worker evidence.
        let mut c = core();
        c.start().unwrap();
        let cancel = request(Command::CancelGeneration(CancelGenerationParams {
            session_id: "s".into(),
            generation_id: "g".into(),
            stream_epoch: "e".into(),
        }));
        assert!(matches!(
            c.submit("caller", cancel.clone()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        c.configure_grant(
            "caller",
            Action::CancelGeneration,
            Scope::Resource("s".into()),
            Some(Grant::Allow),
        )
        .unwrap();
        assert!(matches!(
            c.submit("other", cancel.clone()),
            Err(CoreError::Policy(PolicyError::Denied))
        ));
        assert!(matches!(
            c.submit("caller", cancel.clone()),
            Err(CoreError::Unsupported)
        ));
        assert_eq!(c.resource_snapshot().unwrap().reservations, 0);
        c.shutdown().unwrap();
    }

    #[test]
    fn no_user_generation_before_chat_readiness() {
        let mut c = core();
        c.start().unwrap();
        let generation = request(Command::Generate(GenerateParams {
            session_id: "s".into(),
            instance_id: "i".into(),
            input: "test".into(),
            expected_revision: "r".into(),
            profile_id: "p".into(),
        }));
        assert!(matches!(
            c.submit("a", generation),
            Err(CoreError::Unsupported)
        ));
    }
}

pub mod durable_chat;
