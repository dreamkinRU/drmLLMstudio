use super::*;

impl Core {
    /// No disk access, GPU query, external model or process started by construction.
    pub fn new(budget: Budget) -> Result<Self, CoreError> {
        Ok(Self {
            runtime: Runtime::new(),
            storage: None,
            policy: PolicyEngine::new(),
            resources: Arc::new(
                ResourceGovernor::new(budget).map_err(|_| CoreError::Configuration)?,
            ),
            workers: WorkerSupervisor::new(
                Duration::from_secs(30),
                Duration::from_secs(30),
                Duration::from_secs(5),
            )
            .map_err(|_| CoreError::Configuration)?,
            revision: 0,
            generations: BTreeMap::new(),
            llm_quarantine: Vec::new(),
            llm_retry_after: None,
            performance: PerformanceSnapshot::default(),
        })
    }

    /// Keep a transferred worker, its IPC endpoints and reservation owned until
    /// the entire process scope has exited and its channel threads are drained.
    pub fn quarantine_llm(
        &mut self,
        coordinator: llm_session::Coordinator<Arc<Reservation>, std::process::Child>,
    ) {
        self.llm_quarantine.push(coordinator);
    }

    /// Drive quarantined sessions through an explicit host service tick.
    pub fn poll_llm_quarantine(&mut self, now: Instant) -> usize {
        let before = self.llm_quarantine.len();
        let retry = self.llm_retry_after.is_none_or(|deadline| now >= deadline);
        if retry {
            self.llm_retry_after = now.checked_add(Duration::from_secs(5));
        }
        self.llm_quarantine.retain_mut(|coordinator| {
            if retry {
                let _ = coordinator.retry_quarantined(now);
            }
            coordinator.tick(now).is_none()
        });
        before - self.llm_quarantine.len()
    }

    pub fn quarantined_llm_count(&self) -> usize {
        self.llm_quarantine.len()
    }

    pub(crate) fn next_revision(&self) -> Result<u64, CoreError> {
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
        self.storage = Some(Arc::new(
            StorageWorker::start(path).map_err(|_| CoreError::Storage)?,
        ));
        self.revision = next;
        Ok(())
    }

    pub fn hardware_snapshot(&self) -> Result<drm_platform::HardwarePassport, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        Ok(drm_platform::discover())
    }

    pub fn update_performance(&mut self, snapshot: PerformanceSnapshot) {
        self.performance = snapshot;
    }

    pub fn resource_snapshot(&self) -> Result<Snapshot, CoreError> {
        self.resources.snapshot().map_err(|_| CoreError::Resources)
    }

    /// Number of retained generation coordinators, including unresolved writes.
    pub fn active_generations(&self) -> usize {
        self.generations.len()
    }

    /// No destruction of live worker handles during normal shutdown. Storage join is
    /// synchronous and must run off the UI thread; hard I/O timeout not claimed.
    pub fn shutdown(&mut self) -> Result<(), CoreError> {
        if !self.workers.is_empty()
            || !self.generations.is_empty()
            || !self.llm_quarantine.is_empty()
        {
            return Err(CoreError::WorkersActive);
        }
        let next = self.next_revision()?;
        if let Some(storage) = self.storage.take() {
            match Arc::try_unwrap(storage) {
                Ok(worker) => worker.shutdown().map_err(|_| CoreError::Storage)?,
                Err(shared) => {
                    self.storage = Some(shared);
                    return Err(CoreError::WorkersActive);
                }
            }
        }
        self.runtime.shutdown().map_err(|_| CoreError::Lifecycle)?;
        self.revision = next;
        Ok(())
    }
}
