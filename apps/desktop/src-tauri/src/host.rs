use crate::local_inference;
use drm_composition::{Core, CoreReply, CoreResult};
use drm_contracts::{
    dto::{
        CancelGenerationParams, CancelGenerationResult, Command, GpuInfo, HardwarePassport,
        HistoryEntry, OperationRequest, ReadHistoryParams, StatusResult,
    },
    CONTRACT_VERSION,
};
use drm_policy::{Action, Grant, Scope};
use drm_resources::Budget;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const CALLER: &str = "desktop-diagnostics";

#[derive(Clone)]
pub(crate) struct Host(pub(crate) Arc<Mutex<Core>>, pub(crate) Arc<local_inference::LocalInference>);

impl Host {
    pub(crate) fn new() -> Result<Self, String> {
        // Deny resource admission until the later measured planner is available.
        let mut core = Core::new(Budget { ram_bytes: 0, vram_bytes: BTreeMap::new() })
            .map_err(|e| format!("{e:?}"))?;
        core.start().map_err(|e| format!("{e:?}"))?;
        for action in [Action::ReadStatus, Action::ReadHardware] {
            core.configure_grant(CALLER, action, Scope::Global, Some(Grant::Allow))
                .map_err(|e| format!("{e:?}"))?;
        }
        Ok(Self(Arc::new(Mutex::new(core)), Arc::new(local_inference::LocalInference::default())))
    }

    pub(crate) fn query(&self, command: Command) -> Result<CoreResult, String> {
        let operation_id = match command {
            Command::GetStatus => "desktop-status",
            Command::HardwareSnapshot => "desktop-hardware",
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

    /// Trusted-host only; no Tauri command issues or accepts a launch permit.
    /// A diagnostic build without a compiled policy anchor always fails closed.
    #[cfg(windows)]
    #[allow(dead_code)]
    fn prepare_protected_release(
        policy: &[u8], manifest: &[u8], sbom: &[u8],
        sources: &BTreeMap<String, PathBuf>, fresh_root: &std::path::Path,
    ) -> Result<drm_launch_trust::ProtectedSession, String> {
        drm_launch_trust::issue(policy, manifest, sbom, sources, fresh_root)
            .map(|permit| permit.consume())
            .map_err(|e| e.0.to_string())
    }

    pub(crate) fn status(&self) -> Result<StatusResult, String> {
        match self.query(Command::GetStatus)? {
            CoreResult::Status(value) => Ok(StatusResult {
                state: value.state.as_str().to_owned(),
                model_required: value.model_required,
                inference_available: self.1.available(),
                app_version: None,
                release_tag: None,
                update_result: None,
            }),
            _ => Err("unexpected status response".into()),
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
    pub(crate) fn history(&self, session_id: String, limit: u32, after: Option<String>) -> Result<Vec<HistoryEntry>, String> {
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
            return Err("invalid history request".into());
        }
        let mut core = self.0.lock().map_err(|_| "core unavailable")?;
        Self::ensure_storage(&mut core)?;
        // IPC session identifiers are not proof of ownership.
        // Only trusted host configuration may grant history access.
        let request = OperationRequest {
            contract_version: CONTRACT_VERSION.into(),
            operation_id: "desktop-history".into(),
            request: Command::ReadHistory(ReadHistoryParams { session_id, limit, after }),
        };
        match core.submit_process_history(request).map_err(|e| format!("{e:?}"))? {
            CoreReply::Completed(CoreResult::History(entries)) => Ok(entries
                .iter()
                .map(|entry| HistoryEntry {
                    generation_id: entry.generation_id.clone(),
                    state: entry.state,
                    persisted_seq: entry.persisted_seq,
                })
                .collect()),
            _ => Err("unexpected core response".into()),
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
