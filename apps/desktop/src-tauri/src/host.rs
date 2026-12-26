use crate::CALLER;
use crate::local_inference;
use drm_composition::{Core, CoreError, CoreReply, CoreResult};
use drm_contracts::{
    dto::{
        CancelGenerationParams, CancelGenerationResult, Command, GpuInfo, HardwarePassport,
        HistoryEntry, OperationRequest, PerformanceSnapshot, ReadHistoryParams, StructuredError,
    },
    RetryDisposition, CONTRACT_VERSION,
};
use drm_policy::{Action, Grant, Scope};
use drm_storage::StorageError;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub(crate) struct Host(pub(crate) Arc<Mutex<Core>>, pub(crate) Arc<local_inference::LocalInference>);

/** Host-originated errors preserve domain identity. A failed IPC connection
 * is classified by the TypeScript adapter, never by the native host. */
pub(crate) fn host_read_error(
    operation: &str, code: &str, category: &str, retry: RetryDisposition, message: &str,
) -> StructuredError {
    StructuredError {
        code: code.into(),
        category: category.into(),
        operation_id: operation.into(),
        message: message.into(),
        retry,
        state_impact: "none".into(),
        suggested_action: None,
        diagnostic_id: None,
    }
}

pub(crate) fn host_unavailable(operation: &str) -> StructuredError {
    host_read_error(
        operation, "core.unavailable", "core", RetryDisposition::Manual,
        "The requested local operation is unavailable.",
    )
}

pub(crate) fn core_read_error(operation: &str, failure: CoreError) -> StructuredError {
    match failure {
        // SQLite does not distinguish absent from foreign-owned rows. Neither
        // should the public IPC error: do not disclose another user's history.
        CoreError::StorageFailure(StorageError::Missing | StorageError::AccessDenied) => {
            host_read_error(operation, "storage.not_found", "storage", RetryDisposition::Forbidden,
                "The requested local record was not found.")
        }
        CoreError::StorageFailure(StorageError::Database) => host_read_error(
            operation, "storage.unavailable", "storage", RetryDisposition::Manual,
            "Local storage is unavailable.",
        ),
        CoreError::StorageFailure(StorageError::InvalidInput) => {
            host_read_error(operation, "contract.invalid_params", "contract", RetryDisposition::Forbidden,
                "The local read parameters are invalid.")
        }
        CoreError::Policy(_) => host_read_error(
            operation, "policy.denied", "policy", RetryDisposition::Forbidden,
            "The local read was denied.",
        ),
        _ => host_unavailable(operation),
    }
}

#[derive(Debug)]
pub(crate) enum HostReadFailure {
    InvalidInput,
    Core(CoreError),
    Internal,
}

impl HostReadFailure {
    pub(crate) fn structured(self, operation: &str) -> StructuredError {
        match self {
            Self::InvalidInput => host_read_error(
                operation, "contract.invalid_params", "contract", RetryDisposition::Forbidden,
                "The local read parameters are invalid.",
            ),
            Self::Core(error) => core_read_error(operation, error),
            Self::Internal => host_unavailable(operation),
        }
    }
}

// Existing local self-checks return String and use '?'. The Tauri read
// command boundary instead converts failures to generated StructuredError.
impl From<HostReadFailure> for String {
    fn from(error: HostReadFailure) -> Self {
        format!("{error:?}")
    }
}

impl Host {
    pub(crate) fn query(&self, command: Command) -> Result<CoreResult, String> {
        let operation_id = match command {
            Command::GetStatus => "desktop-status",
            Command::HardwareSnapshot => "desktop-hardware",
            Command::PerformanceSnapshot => "desktop-performance",
            Command::ReadHistory(_) => "desktop-history",
            _ => return Err("unsupported diagnostic command".into()),
        };
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id: operation_id.into(),
            request: command,
        };
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        match core.submit(CALLER, request).map_err(|e| format!("{e:?}"))? {
            CoreReply::Completed(result) => Ok(result),
            _ => Err("unexpected core response".into()),
        }
    }

    pub(crate) fn hardware(&self) -> Result<HardwarePassport, String> {
        match self.query(Command::HardwareSnapshot)? {
            CoreResult::Hardware(value) => Ok(HardwarePassport {
                cpu: value.cpu_brand,
                logical_cpus: value.logical_cpus.and_then(|n| u32::try_from(n).ok()),
                ram_total_bytes: value.ram_total_bytes.map(|n| n.to_string()),
                ram_available_bytes: value.ram_available_bytes.map(|n| n.to_string()),
                gpus: value.gpus.map(|adapters| {
                    adapters
                        .into_iter()
                        .map(|gpu| GpuInfo {
                            name: gpu.name,
                            dedicated_bytes: gpu.dedicated_bytes.map(|n| n.to_string()),
                            software: gpu.software,
                        })
                        .collect()
                }),
                os: value.os,
                architecture: value.architecture.into(),
            }),
            _ => Err("unexpected hardware response".into()),
        }
    }

    pub(crate) fn performance(&self) -> Result<PerformanceSnapshot, String> {
        match self.query(Command::PerformanceSnapshot)? {
            CoreResult::Performance(value) => Ok(*value),
            _ => Err("unexpected performance response".into()),
        }
    }

    /// List sessions for the authenticated local Windows account only.
    pub(crate) fn sessions(&self) -> Result<Vec<String>, String> {
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        Self::ensure_storage(&mut core)?;
        core.list_process_sessions().map_err(|e| format!("{e:?}"))
    }

    pub(crate) fn ensure_storage(core: &mut Core) -> Result<(), String> {
        if !core.storage_active() {
            let base = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            let dir = base.join("drmLLMstudio");
            std::fs::create_dir_all(&dir).map_err(|_| "storage directory unavailable")?;
            core.activate_storage(dir.join("history.sqlite3"))
                .map_err(|e| format!("{e:?}"))?;
        }
        Ok(())
    }

    /// Local durable history read. Storage activates lazily on first use under
    /// the OS app-data directory; local CPU mode reuses the same owned sessions.
    pub(crate) fn history(&self, session_id: String, limit: u32, after: Option<String>) -> Result<Vec<HistoryEntry>, HostReadFailure> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
            || !(1..=1024).contains(&limit)
            || after.as_ref().is_some_and(|cursor| {
                cursor.is_empty()
                    || cursor.len() > 128
                    || cursor.chars().any(char::is_control)
            })
        {
            return Err(HostReadFailure::InvalidInput);
        }
        let mut core = self.0.lock().map_err(|_| HostReadFailure::Internal)?;
        Self::ensure_storage(&mut core).map_err(|_| HostReadFailure::Internal)?;
        // IPC session identifiers are not proof of ownership.
        // Only trusted host configuration may grant history access.
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id: "desktop-history".into(),
            request: Command::ReadHistory(ReadHistoryParams { session_id, limit, after }),
        };
        match core.submit_process_history(request).map_err(HostReadFailure::Core)? {
            CoreReply::Completed(CoreResult::History(entries)) => Ok(entries
                .iter()
                .map(|entry| HistoryEntry {
                    generation_id: entry.generation_id.clone(),
                    state: entry.state,
                    persisted_seq: entry.persisted_seq,
                })
                .collect()),
            _ => Err(HostReadFailure::Internal),
        }
    }

    /// Local CPU stop requests use the owned session/epoch; protected generations
    /// still use the Core deny-default policy. A request is not terminal proof.
    pub(crate) fn cancel_generation(
        &self, session_id: String, generation_id: String,
        stream_epoch: String, operation_id: String,
    ) -> Result<CancelGenerationResult, String> {
        let valid = |value: &str| {
            !value.is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
        };
        if ![&session_id, &generation_id, &stream_epoch, &operation_id]
            .iter().all(|value| valid(value)) {
            return Err("invalid cancellation identity".into());
        }
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id,
            request: Command::CancelGeneration(CancelGenerationParams {
                session_id, generation_id, stream_epoch,
            }),
        };
        if let Some(result) = self.1.cancel(&request)? {
            return Ok(result);
        }
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        match core.submit(CALLER, request).map_err(|error| format!("{error:?}"))? {
            CoreReply::Completed(CoreResult::Cancellation(result)) => Ok(result),
            _ => Err("cancellation not acknowledged".into()),
        }
    }

    /// Idempotent session creation for the authenticated process account.
    pub(crate) fn touch_session(&self, session_id: &str) -> Result<(), String> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err("invalid session id".into());
        }
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        Self::ensure_storage(&mut core)?;
        let caller = Core::process_principal().map_err(|e| format!("{e:?}"))?;
        core.configure_grant(
            &caller,
            Action::CreateSession,
            Scope::Resource(session_id.to_owned()),
            Some(Grant::Allow),
        )
        .map_err(|e| format!("{e:?}"))?;
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id: format!("create-{session_id}"),
            request: Command::CreateSession(drm_contracts::dto::CreateSessionParams {
                session_id: session_id.to_owned(),
            }),
        };
        let result = core.submit(&caller, request);
        core.configure_grant(&caller, Action::CreateSession, Scope::Resource(session_id.to_owned()), None)
            .map_err(|e| format!("{e:?}"))?;
        match result.map_err(|e| format!("{e:?}"))? {
            CoreReply::Completed(CoreResult::SessionCreated { .. }) => Ok(()),
            _ => Err("unexpected core response".into()),
        }
    }

    pub(crate) fn stop(&self) -> Result<(), String> {
        // S06-01 (issue #236, DECISIONS.md clarification 2026-12-21): local processes are
        // host-owned and invisible to Core's shutdown gate. stop_all() MUST run before
        // Core::shutdown(); do not reorder.
        self.1.stop_all()?;
        self.0.lock().map_err(|_| "core unavailable")?
            .shutdown().map_err(|e| format!("{e:?}"))
    }
}
