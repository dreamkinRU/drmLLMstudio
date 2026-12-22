use crate::engine::TTL;
use crate::{Action, ChallengeId, Decision, Grant, PolicyEngine, PolicyError, Scope};
use drm_contracts::dto::{Command, OperationRequest};
use std::time::Instant;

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
