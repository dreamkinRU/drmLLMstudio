//! Adapter contract invariants: error classification, streaming, cancel.

use drm_contracts::GenerationState;
use drm_router::error::{classify_status, RouterError};
use drm_router::provider::{
    CancelToken, ChatRequest, ProviderAdapter, ProviderProfile, StreamEvent, StubAdapter, StubStep,
    Usage,
};

fn request() -> ChatRequest {
    ChatRequest {
        model: "m".to_owned(),
        prompt: "hi".to_owned(),
        max_tokens: 16,
    }
}

#[test]
fn status_classification_is_fail_closed_unknown_is_not_quota() {
    assert_eq!(classify_status(429), RouterError::RateLimited);
    assert_eq!(classify_status(401), RouterError::AuthFailed);
    assert_eq!(classify_status(402), RouterError::PaymentRequired);
    assert_eq!(classify_status(500), RouterError::ServerError(500));
    assert_eq!(classify_status(418), RouterError::ServerError(418));
    // fail-closed: unknown errors never classify as quota
    assert!(!classify_status(500).is_quota_trigger());
    assert!(!classify_status(418).is_quota_trigger());
    assert!(classify_status(429).is_quota_trigger());
}

#[test]
fn only_429_is_a_cloud_trigger_no_heuristics() {
    let policy_off = false;
    assert!(RouterError::RateLimited.is_local_trigger(policy_off));
    assert!(!RouterError::ServerError(500).is_local_trigger(policy_off));
    assert!(!RouterError::Timeout.is_local_trigger(policy_off));
    assert!(!RouterError::ProviderUnavailable.is_local_trigger(policy_off));
    // opt-in local triggers (R-091)
    assert!(RouterError::Timeout.is_local_trigger(true));
    assert!(RouterError::ProviderUnavailable.is_local_trigger(true));
    // cloud rule is strict even with local extras enabled
    assert!(RouterError::RateLimited.is_quota_trigger());
    assert!(!RouterError::ServerError(503).is_quota_trigger());
}

#[test]
fn stub_stream_emits_deltas_then_done_with_usage() {
    let adapter = StubAdapter::responder(
        ProviderProfile::ollama("ollama", "http://127.0.0.1:11434"),
        vec!["Hello".to_owned(), ", world".to_owned()],
        Usage {
            prompt_tokens: 5,
            completion_tokens: 2,
        },
    );
    let mut stream = adapter
        .stream_chat(&request(), &CancelToken::new())
        .unwrap();
    let first = stream.next().unwrap().unwrap();
    assert_eq!(
        first,
        StreamEvent::Delta {
            seq: 0,
            text: "Hello".to_owned()
        }
    );
    let second = stream.next().unwrap().unwrap();
    assert_eq!(
        second,
        StreamEvent::Delta {
            seq: 1,
            text: ", world".to_owned()
        }
    );
    match stream.next().unwrap().unwrap() {
        StreamEvent::Done { state, usage } => {
            assert_eq!(state, GenerationState::Completed);
            assert_eq!(usage.total_tokens(), 7);
        }
        other => panic!("expected Done, got {other:?}"),
    }
    assert!(stream.next().is_none());
}

#[test]
fn cancel_token_terminates_stream_with_cancelled_state() {
    let adapter = StubAdapter::responder(
        ProviderProfile::lm_studio("lmstudio", "http://127.0.0.1:1234"),
        vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
        Usage::default(),
    );
    let cancel = CancelToken::new();
    let mut stream = adapter.stream_chat(&request(), &cancel).unwrap();
    assert!(matches!(
        stream.next().unwrap().unwrap(),
        StreamEvent::Delta { seq: 0, .. }
    ));
    cancel.cancel();
    match stream.next().unwrap().unwrap() {
        StreamEvent::Done { state, .. } => assert_eq!(state, GenerationState::Cancelled),
        other => panic!("expected Cancelled, got {other:?}"),
    }
    assert!(stream.next().is_none());
}

#[test]
fn immediate_failure_is_failover_eligible_error() {
    let adapter = StubAdapter::new(
        ProviderProfile::cloud(
            "groq",
            drm_router::provider::CloudVendor::Groq,
            "https://api.groq.test",
            128 * 1024,
            None,
        ),
        vec![StubStep::Fail(RouterError::RateLimited)],
    );
    let err = adapter
        .stream_chat(&request(), &CancelToken::new())
        .err()
        .unwrap();
    assert_eq!(err, RouterError::RateLimited);
    assert!(err.is_quota_trigger());
}

#[test]
fn exhausted_stub_reports_provider_unavailable() {
    let adapter = StubAdapter::new(
        ProviderProfile::strata("strata", "http://127.0.0.1:9"),
        vec![],
    );
    let err = adapter
        .stream_chat(&request(), &CancelToken::new())
        .err()
        .unwrap();
    assert_eq!(err, RouterError::ProviderUnavailable);
}
