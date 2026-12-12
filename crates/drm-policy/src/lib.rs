//! In-process deny-default policy baseline. Transport must authenticate callers;
//! this crate is not an OS sandbox, broker, secret vault, or durable replay ledger.
#![forbid(unsafe_code)]
use drm_contracts::{
    dto::{Command, OperationRequest},
    validate_version,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_GRANTS: usize = 256;
const MAX_PENDING: usize = 32;
const MAX_INPUT: usize = 1024 * 1024;
const TTL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Action {
    ReadStatus,
    ReadHardware,
    RegisterModel,
    LoadModel,
    Generate,
    CancelGeneration,
    PatchSettings,
    CreateSession,
    ReadGeneration,
    ReadHistory,
}

fn action(command: &Command) -> Action {
    match command {
        Command::GetStatus => Action::ReadStatus,
        Command::HardwareSnapshot => Action::ReadHardware,
        Command::RegisterModel(_) => Action::RegisterModel,
        Command::Load(_) => Action::LoadModel,
        Command::Generate(_) => Action::Generate,
        Command::CancelGeneration(_) => Action::CancelGeneration,
        Command::PatchSettings(_) => Action::PatchSettings,
        Command::CreateSession(_) => Action::CreateSession,
        Command::ReadGeneration(_) => Action::ReadGeneration,
        Command::ReadHistory(_) => Action::ReadHistory,
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Scope {
    Global,
    Resource(String),
}

fn scope(command: &Command) -> Scope {
    match command {
        Command::GetStatus | Command::HardwareSnapshot => Scope::Global,
        Command::RegisterModel(p) => Scope::Resource(p.broker_selection.clone()),
        Command::Load(p) => Scope::Resource(p.artifact_id.clone()),
        Command::Generate(p) => Scope::Resource(p.session_id.clone()),
        Command::CancelGeneration(p) => Scope::Resource(p.session_id.clone()),
        Command::PatchSettings(p) => Scope::Resource(p.scope.clone()),
        Command::CreateSession(p) => Scope::Resource(p.session_id.clone()),
        Command::ReadGeneration(p) => Scope::Resource(p.generation_id.clone()),
        Command::ReadHistory(p) => Scope::Resource(p.session_id.clone()),
    }
}

fn id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 128
}

fn valid(request: &OperationRequest) -> bool {
    if validate_version(&request.contract_version).is_err() || !id(&request.operation_id) {
        return false;
    }
    match &request.request {
        Command::GetStatus | Command::HardwareSnapshot => true,
        Command::RegisterModel(p) => id(&p.broker_selection),
        Command::CreateSession(p) => id(&p.session_id),
        Command::ReadGeneration(p) => id(&p.generation_id),
        Command::ReadHistory(p) => {
            id(&p.session_id) && (1..=1024).contains(&p.limit) && p.after.as_deref().is_none_or(id)
        }
        Command::Load(p) => {
            id(&p.artifact_id)
                && id(&p.engine_build_id)
                && id(&p.profile_id)
                && id(&p.plan_revision)
        }
        Command::CancelGeneration(p) => {
            [
                p.session_id.as_str(),
                p.generation_id.as_str(),
                p.stream_epoch.as_str(),
            ]
            .into_iter()
            .all(|value| id(value) && !value.chars().any(char::is_control))
        }
        Command::Generate(p) => {
            id(&p.session_id)
                && id(&p.instance_id)
                && id(&p.expected_revision)
                && id(&p.profile_id)
                && !p.input.is_empty()
                && p.input.len() <= MAX_INPUT
        }
        Command::PatchSettings(p) => {
            id(&p.scope)
                && id(&p.base_revision)
                && p.max_telemetry_hz.is_some_and(|hz| (1..=60).contains(&hz))
        }
    }
}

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
        let global = matches!(action, Action::ReadStatus | Action::ReadHardware);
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

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> OperationRequest {
        OperationRequest {
            contract_version: "0.2".into(),
            operation_id: "op".into(),
            request: Command::GetStatus,
        }
    }
    fn challenge(p: &mut PolicyEngine, now: Instant) -> ChallengeId {
        p.set_grant("a", Action::ReadStatus, Some(Grant::Confirm))
            .unwrap();
        match p.prepare("a", request(), "r", now).unwrap() {
            Decision::ConfirmationRequired(id) => id,
            _ => panic!("expected confirmation"),
        }
    }
    #[test]
    fn cancellation_requires_exact_caller_and_session_grant() {
        use drm_contracts::dto::CancelGenerationParams;
        let mut policy = PolicyEngine::new();
        let now = Instant::now();
        let request = OperationRequest {
            contract_version: "0.2".into(),
            operation_id: "cancel-1".into(),
            request: Command::CancelGeneration(CancelGenerationParams {
                session_id: "session-a".into(),
                generation_id: "generation-a".into(),
                stream_epoch: "epoch-a".into(),
            }),
        };
        assert!(matches!(
            policy.prepare("caller-a", request.clone(), "r", now),
            Err(PolicyError::Denied)
        ));
        policy
            .set_scoped_grant(
                "caller-a",
                Action::CancelGeneration,
                Scope::Resource("session-a".into()),
                Some(Grant::Allow),
            )
            .unwrap();
        let auth = match policy
            .prepare("caller-a", request.clone(), "r", now)
            .unwrap()
        {
            Decision::Allowed(auth) => auth,
            _ => panic!("missing scoped cancellation authorization"),
        };
        assert_eq!(policy.consume(auth, "caller-a", &request, "r", now), Ok(()));
        assert!(matches!(
            policy.prepare("caller-b", request.clone(), "r", now),
            Err(PolicyError::Denied)
        ));
        let wrong = OperationRequest {
            request: Command::CancelGeneration(CancelGenerationParams {
                session_id: "session-b".into(),
                generation_id: "generation-a".into(),
                stream_epoch: "epoch-a".into(),
            }),
            ..request
        };
        assert!(matches!(
            policy.prepare("caller-a", wrong, "r", now),
            Err(PolicyError::Denied)
        ));
    }
    #[test]
    fn cancellation_rejects_empty_identity() {
        use drm_contracts::dto::CancelGenerationParams;
        let mut policy = PolicyEngine::new();
        policy
            .set_scoped_grant(
                "a",
                Action::CancelGeneration,
                Scope::Resource("s".into()),
                Some(Grant::Allow),
            )
            .unwrap();
        let req = OperationRequest {
            contract_version: "0.2".into(),
            operation_id: "cancel-1".into(),
            request: Command::CancelGeneration(CancelGenerationParams {
                session_id: "s".into(),
                generation_id: "".into(),
                stream_epoch: "e".into(),
            }),
        };
        assert!(matches!(
            policy.prepare("a", req, "r", Instant::now()),
            Err(PolicyError::InvalidRequest)
        ));
    }
    #[test]
    fn cancellation_rejects_control_characters_before_authorization() {
        use drm_contracts::dto::CancelGenerationParams;
        let mut policy = PolicyEngine::new();
        policy
            .set_scoped_grant(
                "a",
                Action::CancelGeneration,
                Scope::Resource("s".into()),
                Some(Grant::Allow),
            )
            .unwrap();
        let request = OperationRequest {
            contract_version: "0.2".into(),
            operation_id: "cancel-2".into(),
            request: Command::CancelGeneration(CancelGenerationParams {
                session_id: "s".into(),
                generation_id: "generation".into(),
                stream_epoch: "bad\ncontrol".into(),
            }),
        };
        assert!(matches!(
            policy.prepare("a", request, "r", Instant::now()),
            Err(PolicyError::InvalidRequest)
        ));
    }
    #[test]
    fn deny_default() {
        assert!(matches!(
            PolicyEngine::new().prepare("a", request(), "r", Instant::now()),
            Err(PolicyError::Denied)
        ));
    }
    #[test]
    fn confirmation_bound_to_caller_and_consumed() {
        let now = Instant::now();
        let mut p = PolicyEngine::new();
        let c = challenge(&mut p, now);
        assert!(matches!(
            p.confirm("b", c, true, "r", now),
            Err(PolicyError::Denied)
        ));
        let auth = p.confirm("a", c, true, "r", now).unwrap().unwrap();
        assert_eq!(p.consume(auth, "a", &request(), "r", now), Ok(()));
        assert!(matches!(
            p.confirm("a", c, true, "r", now),
            Err(PolicyError::Denied)
        ));
    }
    #[test]
    fn changed_request_denied() {
        let now = Instant::now();
        let mut p = PolicyEngine::new();
        let c = challenge(&mut p, now);
        let auth = p.confirm("a", c, true, "r", now).unwrap().unwrap();
        let mut r = request();
        r.operation_id = "other".into();
        assert_eq!(p.consume(auth, "a", &r, "r", now), Err(PolicyError::Denied));
    }
    #[test]
    fn revocation_invalidates_authorization() {
        let now = Instant::now();
        let mut p = PolicyEngine::new();
        let c = challenge(&mut p, now);
        let auth = p.confirm("a", c, true, "r", now).unwrap().unwrap();
        p.set_grant("a", Action::ReadStatus, None).unwrap();
        assert_eq!(
            p.consume(auth, "a", &request(), "r", now),
            Err(PolicyError::Stale)
        );
    }
    #[test]
    fn expiry_and_stale_state() {
        let now = Instant::now();
        let mut p = PolicyEngine::new();
        let c = challenge(&mut p, now);
        assert!(matches!(
            p.confirm("a", c, true, "r", now + TTL),
            Err(PolicyError::Expired)
        ));
        let c = challenge(&mut p, now);
        assert!(matches!(
            p.confirm("a", c, true, "new", now),
            Err(PolicyError::Stale)
        ));
    }
    #[test]
    fn denial_cannot_be_replayed() {
        let now = Instant::now();
        let mut p = PolicyEngine::new();
        let c = challenge(&mut p, now);
        assert!(p.confirm("a", c, false, "r", now).unwrap().is_none());
        assert!(matches!(
            p.confirm("a", c, true, "r", now),
            Err(PolicyError::Denied)
        ));
    }
    #[test]
    fn mutation_grant_is_exact_scope_not_wildcard() {
        use drm_contracts::dto::LoadParams;
        let mut p = PolicyEngine::new();
        let now = Instant::now();
        assert_eq!(
            p.set_grant("a", Action::LoadModel, Some(Grant::Allow)),
            Err(PolicyError::InvalidRequest)
        );
        p.set_scoped_grant(
            "a",
            Action::LoadModel,
            Scope::Resource("allowed".into()),
            Some(Grant::Confirm),
        )
        .unwrap();
        let load = |artifact: &str| OperationRequest {
            contract_version: "0.2".into(),
            operation_id: "load".into(),
            request: Command::Load(LoadParams {
                artifact_id: artifact.into(),
                engine_build_id: "engine".into(),
                profile_id: "p".into(),
                plan_revision: "r".into(),
            }),
        };
        assert!(matches!(
            p.prepare("a", load("other"), "r", now),
            Err(PolicyError::Denied)
        ));
        assert!(matches!(
            p.prepare("a", load("allowed"), "r", now),
            Ok(Decision::ConfirmationRequired(_))
        ));
    }
    #[test]
    fn authorization_cannot_cross_engine_instance() {
        let now = Instant::now();
        let mut a = PolicyEngine::new();
        let mut b = PolicyEngine::new();
        let c = challenge(&mut a, now);
        challenge(&mut b, now);
        let auth = a.confirm("a", c, true, "r", now).unwrap().unwrap();
        assert_eq!(
            b.consume(auth, "a", &request(), "r", now),
            Err(PolicyError::Denied)
        );
    }
    #[test]
    fn cancelled_challenge_cannot_authorize() {
        let now = Instant::now();
        let mut p = PolicyEngine::new();
        let c = challenge(&mut p, now);
        assert_eq!(p.cancel_confirmation("b", c), Err(PolicyError::Denied));
        p.cancel_confirmation("a", c).unwrap();
        assert!(matches!(
            p.confirm("a", c, true, "r", now),
            Err(PolicyError::Denied)
        ));
    }
}
