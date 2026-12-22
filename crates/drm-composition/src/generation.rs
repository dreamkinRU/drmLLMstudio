use super::*;

impl Core {
    /// Request cancellation on the bound scope. The returned directive must
    /// be delivered by the trusted transport; it is not an acknowledgement.
    #[allow(dead_code)]
    pub(crate) fn stop_generation_worker(
        &mut self,
        id: &str,
        now: Instant,
    ) -> Result<Option<WorkerEvent>, CoreError> {
        let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
        let worker = active.worker.ok_or(CoreError::Lifecycle)?;
        if active.scope_exited {
            return Ok(None);
        }
        active.chat.request_cancel().map_err(CoreError::Chat)?;
        if let Some(transport) = &active.transport {
            transport.request_cancel();
        }
        if let Some(transport) = &mut active.drmf {
            transport.gate.cancel();
            transport
                .outgoing
                .request_cancel(transport.wire_id)
                .map_err(|_| CoreError::Lifecycle)?;
        }
        self.workers
            .request_stop(worker, now)
            .map_err(|_| CoreError::Lifecycle)
    }

    /// Trusted host cancellation intent. Actual worker delivery is separate.
    #[allow(dead_code)]
    pub(crate) fn request_generation_cancel(&mut self, id: &str) -> Result<bool, CoreError> {
        self.generations
            .get_mut(id)
            .ok_or(CoreError::Lifecycle)?
            .chat
            .request_cancel()
            .map_err(CoreError::Chat)
    }

    /// Trusted host resubscription; external callers require policy authorization.
    #[allow(dead_code)]
    pub(crate) fn generation_snapshot(
        &self,
        id: &str,
    ) -> Result<drm_contracts::dto::Snapshot, CoreError> {
        self.generations
            .get(id)
            .ok_or(CoreError::Lifecycle)?
            .chat
            .snapshot()
            .map_err(CoreError::Chat)
    }

    /// Authorize a live snapshot using the same scope as historical reads.
    #[allow(dead_code)]
    pub(crate) fn authorized_generation_snapshot(
        &mut self,
        caller: &str,
        request: OperationRequest,
    ) -> Result<drm_contracts::dto::Snapshot, CoreError> {
        let Command::ReadGeneration(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        let id = params.generation_id.clone();
        let revision = self.revision.to_string();
        let Decision::Allowed(auth) = self
            .policy
            .prepare(caller, request.clone(), &revision, Instant::now())
            .map_err(CoreError::Policy)?
        else {
            return Err(CoreError::Unsupported);
        };
        self.policy
            .consume(auth, caller, &request, &revision, Instant::now())
            .map_err(CoreError::Policy)?;
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_generation_owned(caller.to_owned(), id.clone())
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        self.generation_snapshot(&id)
    }

    /// Transport supplies the worker identity from its owned channel, never
    /// from a frame payload. Exited scopes may still have buffered frames.
    #[allow(dead_code)]
    pub(crate) fn verify_worker_generation(
        &self,
        worker: WorkerId,
        id: &str,
    ) -> Result<(), CoreError> {
        match self.generations.get(id) {
            Some(active) if active.worker == Some(worker) => Ok(()),
            _ => Err(CoreError::Lifecycle),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn accept_worker_delta(
        &mut self,
        worker: WorkerId,
        delta: drm_contracts::dto::Delta,
    ) -> Result<(), CoreError> {
        self.verify_worker_generation(worker, &delta.generation_id)?;
        self.accept_generation_delta(delta)
    }

    #[allow(dead_code)]
    pub(crate) fn accept_worker_terminal(
        &mut self,
        worker: WorkerId,
        id: &str,
        epoch: &str,
        through: drm_contracts::Sequence,
        state: drm_contracts::GenerationState,
    ) -> Result<(), CoreError> {
        self.verify_worker_generation(worker, id)?;
        self.accept_generation_terminal(id, epoch, through, state)
    }

    /// Trusted worker frame path; the coordinator checks generation and epoch.
    #[allow(dead_code)]
    pub(crate) fn accept_generation_delta(
        &mut self,
        delta: drm_contracts::dto::Delta,
    ) -> Result<(), CoreError> {
        self.generations
            .get_mut(&delta.generation_id)
            .ok_or(CoreError::Lifecycle)?
            .chat
            .accept_delta(delta)
            .map_err(CoreError::Chat)
    }

    /// Trusted worker terminal path. Resource release still requires scope exit.
    #[allow(dead_code)]
    pub(crate) fn accept_generation_terminal(
        &mut self,
        id: &str,
        epoch: &str,
        through: drm_contracts::Sequence,
        state: drm_contracts::GenerationState,
    ) -> Result<(), CoreError> {
        self.generations
            .get_mut(id)
            .ok_or(CoreError::Lifecycle)?
            .chat
            .accept_terminal(id, epoch, through, state)
            .map_err(CoreError::Chat)
    }

    /// Internal worker-scope exit path. Retain the reservation on uncertain
    /// storage outcomes; only release after a durable terminal is confirmed.
    #[allow(dead_code)]
    pub(crate) fn finish_generation_after_scope_exit(&mut self, id: &str) -> Result<(), CoreError> {
        let active = self.generations.get_mut(id).ok_or(CoreError::Lifecycle)?;
        if active.worker.is_some() && !active.scope_exited {
            return Err(CoreError::WorkersActive);
        }
        if active.transport.is_some()
            || active.closing_transport.is_some()
            || active.drmf.is_some()
            || !active.drmf_closing.is_empty()
            || active.drmf_closing_writer.is_some()
        {
            return Err(CoreError::WorkersActive);
        }
        let snapshot = active.chat.snapshot().map_err(CoreError::Chat)?;
        if matches!(
            snapshot.status,
            drm_contracts::GenerationState::Created
                | drm_contracts::GenerationState::Streaming
                | drm_contracts::GenerationState::Stopping
        ) {
            active
                .chat
                .interrupt_after_scope_exit()
                .map_err(CoreError::Chat)?;
        }
        self.generations.remove(id);
        Ok(())
    }
}
