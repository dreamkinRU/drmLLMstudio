use super::*;

impl Core {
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
                | Command::PerformanceSnapshot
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

    /// Trusted host identity, never supplied by IPC.
    pub fn process_principal() -> Result<String, CoreError> {
        drm_platform::current_process_principal()
            .map(|principal| principal.as_str().to_owned())
            .map_err(|_| CoreError::Policy(PolicyError::Denied))
    }

    /// Return only durable sessions owned by the authenticated OS principal.
    pub fn list_process_sessions(&self) -> Result<Vec<String>, CoreError> {
        let caller = Self::process_principal()?;
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .list_sessions_owned(caller)
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)
    }

    /// Local history authorization is scoped to one request and one OS account.
    pub fn submit_process_history(
        &mut self,
        request: OperationRequest,
    ) -> Result<CoreReply, CoreError> {
        let caller = Self::process_principal()?;
        let Command::ReadHistory(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        let scope = Scope::Resource(params.session_id.clone());
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_history_owned(caller.clone(), params.session_id.clone(), 1)
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        self.configure_grant(
            &caller,
            Action::ReadHistory,
            scope.clone(),
            Some(Grant::Allow),
        )?;
        let result = self.submit(&caller, request);
        self.configure_grant(&caller, Action::ReadHistory, scope, None)?;
        result
    }

    /// Read one durable generation for the authenticated local account.
    pub fn submit_process_generation(
        &mut self,
        request: OperationRequest,
    ) -> Result<CoreReply, CoreError> {
        let caller = Self::process_principal()?;
        let Command::ReadGeneration(params) = &request.request else {
            return Err(CoreError::Unsupported);
        };
        let scope = Scope::Resource(params.generation_id.clone());
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_generation_owned(caller.clone(), params.generation_id.clone())
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)?;
        self.configure_grant(
            &caller,
            Action::ReadGeneration,
            scope.clone(),
            Some(Grant::Allow),
        )?;
        let result = self.submit(&caller, request);
        self.configure_grant(&caller, Action::ReadGeneration, scope, None)?;
        result
    }

    /// Batch read of multiple durable generations for the authenticated local
    /// account. Single storage round-trip and single SQLite snapshot for all
    /// requested IDs, replacing the N+1 pattern of repeated
    /// submit_process_generation calls. Fail-closed: any foreign, missing, or
    /// invalid id rejects the entire batch. Returns records in request order.
    /// Trusted host entry point: caller is derived from the OS principal, never
    /// from IPC; ownership is enforced inside the storage transaction.
    pub fn submit_process_generations_batch(
        &mut self,
        generation_ids: Vec<String>,
    ) -> Result<Vec<drm_storage::GenerationRecord>, CoreError> {
        if generation_ids.is_empty()
            || generation_ids
                .iter()
                .any(|id| id.is_empty() || id.len() > 128 || id.chars().any(char::is_control))
        {
            return Err(CoreError::Configuration);
        }
        let caller = Self::process_principal()?;
        self.storage
            .as_ref()
            .ok_or(CoreError::Storage)?
            .query_generations_batch_owned(caller, generation_ids)
            .map_err(CoreError::StorageFailure)?
            .recv()
            .map_err(|_| CoreError::Storage)?
            .map_err(CoreError::StorageFailure)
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

    pub(crate) fn execute(
        &mut self,
        caller: &str,
        auth: Authorization,
    ) -> Result<CoreReply, CoreError> {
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
            Command::PerformanceSnapshot => {
                let mut snapshot = self.performance.clone();
                let (ram_total, ram_available) = drm_platform::ram_snapshot();
                snapshot.ram_total_bytes = ram_total.map(|value| value.to_string());
                snapshot.ram_available_bytes = ram_available.map(|value| value.to_string());
                CoreResult::Performance(Box::new(snapshot))
            }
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
                    .query_generation_owned(caller.to_owned(), p.generation_id)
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
                    .query_history_after_owned(caller.to_owned(), p.session_id, p.limit, p.after)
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
}
