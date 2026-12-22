use super::*;

impl Core {
    /// Admit under the authenticated local principal and existing policy.
    pub fn admit_process_generation(
        &mut self,
        request: OperationRequest,
        launch: &GenerationLaunch,
    ) -> Result<(), CoreError> {
        let caller = Self::process_principal()?;
        self.authorize_generation(&caller, request, launch)
    }

    pub fn process_generation_snapshot(
        &mut self,
        request: OperationRequest,
    ) -> Result<drm_contracts::dto::Snapshot, CoreError> {
        let caller = Self::process_principal()?;
        self.authorized_generation_snapshot(&caller, request)
    }

    /// Requests cancellation; only a worker terminal confirms completion.
    pub fn cancel_process_generation(
        &mut self,
        request: OperationRequest,
        now: Instant,
    ) -> Result<(), CoreError> {
        let caller = Self::process_principal()?;
        let Command::CancelGeneration(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        let id = params.generation_id.clone();
        let revision = self.revision.to_string();
        let Decision::Allowed(auth) = self
            .policy
            .prepare(&caller, request.clone(), &revision, now)
            .map_err(CoreError::Policy)?
        else {
            return Err(CoreError::Unsupported);
        };
        self.policy
            .consume(auth, &caller, &request, &revision, now)
            .map_err(CoreError::Policy)?;
        let record = self
            .storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_generation_owned(caller, id.clone())
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        if record.session_id != params.session_id
            || self.generation_snapshot(&id)?.stream_epoch != params.stream_epoch
        {
            return Err(CoreError::Configuration);
        }
        self.stop_generation_worker(&id, now)?;
        Ok(())
    }

    /// Host-only rollback after confirming no child was launched or adopted.
    pub fn abandon_unbound_generation(&mut self, id: &str) -> Result<(), CoreError> {
        let active = self.generations.get(id).ok_or(CoreError::Lifecycle)?;
        if active.worker.is_some() {
            return Err(CoreError::WorkersActive);
        }
        self.finish_generation_after_scope_exit(id)
    }

    /// Product First local-mode persistence, independent of protected release.
    /// The SQLite worker verifies that this process principal owns the session.
    /// This API is host-only; no caller or path is accepted from a model frame.
    pub fn start_process_local_chat(
        &mut self,
        generation: String,
        session: String,
        epoch: String,
        prompt: String,
    ) -> Result<LocalChat, CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        let caller = Self::process_principal()?;
        let storage = Arc::clone(self.storage.as_ref().ok_or(CoreError::Storage)?);
        let chat = durable_chat::DurableChat::start_for_owner(
            storage,
            caller,
            generation.clone(),
            session,
            epoch.clone(),
            prompt,
            "local-cpu-gguf-v1".into(),
        )
        .map_err(CoreError::Chat)?;
        Ok(LocalChat {
            chat,
            generation,
            epoch,
            through: drm_contracts::Sequence::ZERO,
        })
    }

    /// Trusted launch adapter supplies resolved instance/profile identity,
    /// immutable profile snapshot and resource estimate, never UI estimates.
    #[allow(dead_code)]
    pub(crate) fn authorize_generation(
        &mut self,
        caller: &str,
        request: OperationRequest,
        launch: &GenerationLaunch,
    ) -> Result<(), CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        let Command::Generate(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        if params.instance_id != launch.instance_id || params.profile_id != launch.profile_id {
            return Err(CoreError::Configuration);
        }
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
            .query_history_owned(caller.to_owned(), params.session_id.clone(), 1)
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        self.admit_generation_inner(
            Some(caller.to_owned()),
            launch.generation_id.clone(),
            params.session_id.clone(),
            launch.epoch.clone(),
            params.input.clone(),
            launch.profile_snapshot.clone(),
            launch.resources.clone(),
        )
    }

    /// Internal admission primitive; caller must already be authorized and
    /// supply a trusted resource estimate. Not an IPC entry point.
    #[cfg(test)]
    pub(crate) fn admit_generation(
        &mut self,
        id: String,
        session: String,
        epoch: String,
        prompt: String,
        profile: String,
        resources: drm_resources::Request,
    ) -> Result<(), CoreError> {
        self.admit_generation_inner(
            Some("a".into()),
            id,
            session,
            epoch,
            prompt,
            profile,
            resources,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn admit_generation_inner(
        &mut self,
        caller: Option<String>,
        id: String,
        session: String,
        epoch: String,
        prompt: String,
        profile: String,
        resources: drm_resources::Request,
    ) -> Result<(), CoreError> {
        if self.status().state != RuntimeState::Ready {
            return Err(CoreError::Lifecycle);
        }
        if self.generations.contains_key(&id) {
            return Err(CoreError::Lifecycle);
        }
        let storage = self.storage.as_ref().ok_or(CoreError::Storage)?;
        let reservation = self
            .resources
            .reserve(resources)
            .map_err(|_| CoreError::Resources)?;
        let chat = match caller {
            Some(caller) => durable_chat::DurableChat::start_for_owner(
                Arc::clone(storage),
                caller,
                id.clone(),
                session,
                epoch,
                prompt,
                profile,
            ),
            None => durable_chat::DurableChat::start_owned(
                Arc::clone(storage),
                id.clone(),
                session,
                epoch,
                prompt,
                profile,
            ),
        }
        .map_err(CoreError::Chat)?;
        self.generations.insert(
            id,
            ActiveGeneration {
                chat,
                _reservation: Arc::new(reservation),
                worker: None,
                scope_exited: false,
                piped: false,
                drmf: None,
                drmf_bound: false,
                drmf_closing: Vec::new(),
                drmf_closing_writer: None,
                transport: None,
                closing_transport: None,
            },
        );
        Ok(())
    }

    /// Adopt a trusted direct child only for an admitted generation.
    /// On rejection the launch adapter retains the child and must reap it.
    #[allow(dead_code)]
    pub fn bind_generation_worker(
        &mut self,
        id: &str,
        child: std::process::Child,
        now: Instant,
    ) -> Result<WorkerId, (CoreError, std::process::Child)> {
        let Some(active) = self.generations.get_mut(id) else {
            return Err((CoreError::Lifecycle, child));
        };
        if active.worker.is_some() || active.scope_exited {
            return Err((CoreError::Lifecycle, child));
        }
        let worker = self
            .workers
            .adopt_trusted_child(child, Arc::clone(&active._reservation), now)
            .map_err(|(_, child, _)| (CoreError::Lifecycle, child))?;
        active.worker = Some(worker);
        Ok(worker)
    }

    /// Host-only readiness check before dispatching the admitted prompt.
    pub fn generation_negotiated(&self, id: &str) -> Result<bool, CoreError> {
        let active = self.generations.get(id).ok_or(CoreError::Lifecycle)?;
        Ok(active.drmf.as_ref().is_some_and(|transport| {
            transport.gate.is_negotiated()
                && !transport.gate.is_dispatched()
                && !active.scope_exited
                && transport.eof == [false, false]
        }))
    }
}
