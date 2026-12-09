//! Typed composition candidate. Explicit activation only; no external IPC gateway.
#![forbid(unsafe_code)]
use drm_policy::PolicyEngine;
use drm_resources::{Budget, Reservation, ResourceGovernor, Snapshot};
use drm_runtime::{worker::WorkerSupervisor, Runtime, RuntimeState, RuntimeStatus};
use drm_storage::StorageWorker;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoreError {
    Configuration,
    Lifecycle,
    Storage,
    WorkersActive,
    Resources,
}

pub struct Core {
    runtime: Runtime,
    storage: Option<StorageWorker>,
    _policy: PolicyEngine,
    resources: ResourceGovernor,
    workers: WorkerSupervisor<Reservation>,
}
impl Core {
    /// No disk access, GPU query, external model or process started by construction.
    pub fn new(budget: Budget) -> Result<Self, CoreError> {
        Ok(Self {
            runtime: Runtime::new(),
            storage: None,
            _policy: PolicyEngine::new(),
            resources: ResourceGovernor::new(budget).map_err(|_| CoreError::Configuration)?,
            workers: WorkerSupervisor::new(
                Duration::from_secs(30),
                Duration::from_secs(30),
                Duration::from_secs(5),
            )
            .map_err(|_| CoreError::Configuration)?,
        })
    }
    pub fn start(&mut self) -> Result<(), CoreError> {
        self.runtime.start().map_err(|_| CoreError::Lifecycle)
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
        self.storage = Some(StorageWorker::start(path).map_err(|_| CoreError::Storage)?);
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
    /// No destruction of live worker handles during normal shutdown. Storage join is
    /// synchronous and must run off the UI thread; hard I/O timeout not claimed.
    pub fn shutdown(&mut self) -> Result<(), CoreError> {
        if !self.workers.is_empty() {
            return Err(CoreError::WorkersActive);
        }
        if let Some(storage) = self.storage.take() {
            storage.shutdown().map_err(|_| CoreError::Storage)?;
        }
        self.runtime.shutdown().map_err(|_| CoreError::Lifecycle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    fn core() -> Core {
        Core::new(Budget {
            ram_bytes: 1024,
            vram_bytes: BTreeMap::new(),
        })
        .unwrap()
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
}
