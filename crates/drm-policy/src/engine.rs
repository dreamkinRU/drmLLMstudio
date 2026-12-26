use crate::request::{action, id, scope, valid, Action, Scope};
use drm_contracts::dto::{Command, OperationRequest};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_GRANTS: usize = 256;
const MAX_PENDING: usize = 32;
pub(crate) const TTL: Duration = Duration::from_secs(30);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Grant {
    Allow,
    Confirm,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PolicyError {
    Denied,
    InvalidRequest,
    Capacity,
    Stale,
    Expired,
    Conflict,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ChallengeId(u64);

struct Binding {
    issuer: Arc<()>,
    caller: String,
    request: OperationRequest,
    policy_revision: u64,
    state_revision: String,
    expires: Instant,
}
/// Linear, opaque capability: cannot be cloned or constructed outside this module.
/// Internal scheduler must also reserve durable OperationId before side effects.
pub struct Authorization(Box<Binding>);

impl Authorization {
    /// Read the exact bound request; this does not authorize or consume it.
    pub fn request(&self) -> &OperationRequest {
        &self.0.request
    }
}

pub enum Decision {
    Allowed(Authorization),
    ConfirmationRequired(ChallengeId),
}

pub struct PolicyEngine {
    issuer: Arc<()>,
    revision: u64,
    next: u64,
    grants: BTreeMap<(String, Action, Scope), Grant>,
    pending: BTreeMap<ChallengeId, Binding>,
}

impl Default for PolicyEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PolicyEngine {
    pub fn new() -> Self {
        Self {
            issuer: Arc::new(()),
            revision: 0,
            next: 0,
            grants: BTreeMap::new(),
            pending: BTreeMap::new(),
        }
    }

    /// Trusted composition/admin control only; never expose this as a user IPC command.
    pub fn set_grant(
        &mut self,
        caller: &str,
        action: Action,
        grant: Option<Grant>,
    ) -> Result<(), PolicyError> {
        self.set_scoped_grant(caller, action, Scope::Global, grant)
    }

    /// Global grants only for read-only global queries. Mutating requests use exact resource scopes.
    /// Additional nested resource/capability checks belong to the owning domain before effects.
    pub fn set_scoped_grant(
        &mut self,
        caller: &str,
        action: Action,
        scope: Scope,
        grant: Option<Grant>,
    ) -> Result<(), PolicyError> {
        let global = matches!(
            action,
            Action::ReadStatus | Action::ReadHardware | Action::ReadPerformance
        );
        if !id(caller)
            || match &scope {
                Scope::Global => !global,
                Scope::Resource(value) => global || !id(value),
            }
        {
            return Err(PolicyError::InvalidRequest);
        }
        let key = (caller.to_owned(), action, scope);
        if grant.is_some() && self.grants.len() >= MAX_GRANTS && !self.grants.contains_key(&key) {
            return Err(PolicyError::Capacity);
        }
        let revision = self.revision.checked_add(1).ok_or(PolicyError::Capacity)?;
        if let Some(grant) = grant {
            self.grants.insert(key, grant);
        } else {
            self.grants.remove(&key);
        }
        self.revision = revision;
        self.pending.clear();
        Ok(())
    }

    pub fn prepare(
        &mut self,
        caller: &str,
        request: OperationRequest,
        state_revision: &str,
        now: Instant,
    ) -> Result<Decision, PolicyError> {
        if !id(caller) || !id(state_revision) || !valid(&request) {
            return Err(PolicyError::InvalidRequest);
        }
        // Validate domain revision declared by the request where applicable.
        match &request.request {
            Command::Generate(p) if p.expected_revision != state_revision => {
                return Err(PolicyError::Stale)
            }
            Command::PatchSettings(p) if p.base_revision != state_revision => {
                return Err(PolicyError::Stale)
            }
            Command::Load(p) if p.plan_revision != state_revision => {
                return Err(PolicyError::Stale)
            }
            _ => {}
        }
        let grant = self
            .grants
            .get(&(
                caller.to_owned(),
                action(&request.request),
                scope(&request.request),
            ))
            .copied()
            .ok_or(PolicyError::Denied)?;
        self.pending.retain(|_, binding| binding.expires > now);
        if self.pending.values().any(|binding| {
            binding.caller == caller && binding.request.operation_id == request.operation_id
        }) {
            return Err(PolicyError::Conflict);
        }
        let binding = Binding {
            issuer: Arc::clone(&self.issuer),
            caller: caller.to_owned(),
            request,
            policy_revision: self.revision,
            state_revision: state_revision.to_owned(),
            expires: now.checked_add(TTL).ok_or(PolicyError::Capacity)?,
        };
        match grant {
            Grant::Allow => Ok(Decision::Allowed(Authorization(Box::new(binding)))),
            Grant::Confirm => {
                if self.pending.len() >= MAX_PENDING {
                    return Err(PolicyError::Capacity);
                }
                self.next = self.next.checked_add(1).ok_or(PolicyError::Capacity)?;
                let challenge = ChallengeId(self.next);
                self.pending.insert(challenge, binding);
                Ok(Decision::ConfirmationRequired(challenge))
            }
        }
    }

    /// Only a trusted confirmation UI path can supply the authenticated caller and decision.
    pub fn confirm(
        &mut self,
        caller: &str,
        challenge: ChallengeId,
        approve: bool,
        state_revision: &str,
        now: Instant,
    ) -> Result<Option<Authorization>, PolicyError> {
        let binding = self.pending.get(&challenge).ok_or(PolicyError::Denied)?;
        if binding.caller != caller {
            return Err(PolicyError::Denied);
        }
        let binding = self.pending.remove(&challenge).ok_or(PolicyError::Denied)?;
        if now >= binding.expires {
            return Err(PolicyError::Expired);
        }
        if binding.policy_revision != self.revision || binding.state_revision != state_revision {
            return Err(PolicyError::Stale);
        }
        if !approve {
            return Ok(None);
        }
        Ok(Some(Authorization(Box::new(binding))))
    }

    pub fn cancel_confirmation(
        &mut self,
        caller: &str,
        challenge: ChallengeId,
    ) -> Result<(), PolicyError> {
        if self
            .pending
            .get(&challenge)
            .is_none_or(|binding| binding.caller != caller)
        {
            return Err(PolicyError::Denied);
        }
        self.pending.remove(&challenge);
        Ok(())
    }

    /// Consumes authorization before an effect. Durable replay prevention must be
    /// provided by the owning operation/storage domain, not this in-memory token.
    pub fn consume(
        &self,
        auth: Authorization,
        caller: &str,
        request: &OperationRequest,
        state_revision: &str,
        now: Instant,
    ) -> Result<(), PolicyError> {
        let b = auth.0;
        if !Arc::ptr_eq(&b.issuer, &self.issuer) || b.caller != caller || &b.request != request {
            return Err(PolicyError::Denied);
        }
        if now >= b.expires {
            return Err(PolicyError::Expired);
        }
        if b.policy_revision != self.revision || b.state_revision != state_revision {
            return Err(PolicyError::Stale);
        }
        self.grants
            .get(&(
                caller.to_owned(),
                action(&request.request),
                scope(&request.request),
            ))
            .ok_or(PolicyError::Denied)?;
        Ok(())
    }
}
