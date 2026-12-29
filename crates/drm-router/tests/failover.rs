//! Failover chain + circuit breaker + routing journal integration.

use drm_router::circuit::BreakerState;
use drm_router::credentials::Secret;
use drm_router::error::RouterError;
use drm_router::failover::{FailoverPolicy, RouteContext, Router};
use drm_router::journal::SharedMemoryJournal;
use drm_router::matrix::{Matrix, ModelEntry, TaskSpec};
use drm_router::provider::{
    CancelToken, ChatRequest, CloudVendor, ProviderProfile, StubAdapter, StubStep, Usage,
};
use drm_router::quota::{Price, QuotaLimits, QuotaTracker};

fn request() -> ChatRequest {
    ChatRequest {
        model: "llama-local".to_owned(),
        prompt: "hi".to_owned(),
        max_tokens: 16,
    }
}

fn matrix() -> Matrix {
    Matrix::new(vec![
        ModelEntry::local("llama-local", "ollama", 8192, 6.0),
        ModelEntry::local("qwen-local", "lmstudio", 32768, 8.0),
        ModelEntry::cloud("cloud-a", "groq", 128_000),
    ])
}

fn router_with(
    policy: FailoverPolicy,
    ollama_steps: Vec<StubStep>,
    lm_steps: Vec<StubStep>,
    groq_steps: Vec<StubStep>,
) -> (Router, SharedMemoryJournal) {
    let journal = SharedMemoryJournal::default();
    let handle = journal.clone();
    let mut router = Router::new(matrix(), Box::new(journal), policy);
    router.set_now(1_700_000_000);
    router.add_adapter(Box::new(StubAdapter::new(
        ProviderProfile::ollama("ollama", "http://127.0.0.1:11434"),
        ollama_steps,
    )));
    router.add_adapter(Box::new(StubAdapter::new(
        ProviderProfile::lm_studio("lmstudio", "http://127.0.0.1:1234"),
        lm_steps,
    )));
    router.add_adapter(Box::new(StubAdapter::new(
        ProviderProfile::cloud(
            "groq",
            CloudVendor::Groq,
            "https://api.groq.test/v1",
            128 * 1024,
            Some(Secret::new("sk-groq-test-secret")),
        ),
        groq_steps,
    )));
    (router, handle)
}

#[test]
fn local_first_route_streams_and_journal_records_completion() {
    let (mut router, journal) = router_with(
        FailoverPolicy::default(),
        vec![StubStep::Deltas(
            vec!["hi".to_owned()],
            Usage {
                prompt_tokens: 3,
                completion_tokens: 1,
            },
        )],
        vec![],
        vec![],
    );
    let outcome = router
        .route("req-1", &TaskSpec::chat(100), &request())
        .unwrap();
    assert_eq!(outcome.decision.provider, "ollama");
    assert_eq!(outcome.decision.reason, "local-first");
    let events: Vec<_> = outcome.stream.collect();
    assert_eq!(events.len(), 2);
    let task = TaskSpec::chat(100);
    router
        .finish(
            &RouteContext {
                request_id: "req-1",
                task: &task,
                decision: &outcome.decision,
            },
            &outcome.attempts,
            Usage {
                prompt_tokens: 3,
                completion_tokens: 1,
            },
            true,
            std::time::Instant::now(),
        )
        .unwrap();
    let lines = journal.lines();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("\"request_id\":\"req-1\""));
    assert!(lines[0].contains("\"outcome\":\"completed\""));
    assert!(lines[0].contains("\"provider\":\"ollama\""));
    assert!(
        !lines[0].contains("sk-groq-test-secret"),
        "journal must be redacted"
    );
    let stats = router.matrix.stats("ollama", "llama-local");
    assert_eq!(stats.attempts, 1);
    assert_eq!(stats.successes, 1);
}

#[test]
fn cloud_429_triggers_failover_to_next_hop() {
    let policy = FailoverPolicy {
        allow_cloud: true,
        ..Default::default()
    };
    let (mut router, _journal) = router_with(
        policy,
        vec![StubStep::Fail(RouterError::RateLimited)],
        vec![StubStep::Fail(RouterError::RateLimited)],
        vec![StubStep::Deltas(
            vec!["cloud answer".to_owned()],
            Usage::default(),
        )],
    );
    let outcome = router
        .route("req-2", &TaskSpec::chat(100), &request())
        .unwrap();
    // ollama 429 -> lmstudio 429 -> groq (cloud, opted in) answers
    assert_eq!(outcome.decision.provider, "ollama");
    let providers: Vec<&str> = outcome
        .attempts
        .iter()
        .map(|a| a.provider.as_str())
        .collect();
    assert_eq!(providers, vec!["ollama", "lmstudio", "groq"]);
    assert!(outcome.attempts[2].ok);
    assert_eq!(outcome.attempts[0].error, Some("quota_429"));
    assert_eq!(outcome.attempts[1].error, Some("quota_429"));
}

#[test]
fn all_hops_429_returns_no_provider_with_full_journal() {
    let policy = FailoverPolicy {
        allow_cloud: true,
        ..Default::default()
    };
    let (mut router, journal) = router_with(
        policy,
        vec![StubStep::Fail(RouterError::RateLimited)],
        vec![StubStep::Fail(RouterError::RateLimited)],
        vec![StubStep::Fail(RouterError::RateLimited)],
    );
    let err = router
        .route("req-2b", &TaskSpec::chat(100), &request())
        .err()
        .unwrap();
    assert_eq!(err, RouterError::NoProviderAvailable);
    let lines = journal.lines();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("\"outcome\":\"no_provider\""));
    assert!(lines[0].contains("quota_429"));
}

#[test]
fn non_429_error_does_not_fail_over() {
    let (mut router, journal) = router_with(
        FailoverPolicy::default(),
        vec![StubStep::Fail(RouterError::ServerError(500))],
        vec![StubStep::Deltas(vec!["x".to_owned()], Usage::default())],
        vec![],
    );
    let err = router
        .route("req-3", &TaskSpec::chat(100), &request())
        .err()
        .unwrap();
    assert_eq!(err, RouterError::ServerError(500));
    let lines = journal.lines();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("\"outcome\":\"failed\""));
    assert!(lines[0].contains("\"error\":\"server_error\""));
}

#[test]
fn allow_cloud_false_keeps_cloud_out_of_chain() {
    let (mut router, _journal) = router_with(
        FailoverPolicy::default(), // allow_cloud = false
        vec![StubStep::Fail(RouterError::RateLimited)],
        vec![StubStep::Deltas(vec!["local".to_owned()], Usage::default())],
        vec![StubStep::Deltas(vec!["cloud".to_owned()], Usage::default())],
    );
    let outcome = router
        .route("req-4", &TaskSpec::chat(100), &request())
        .unwrap();
    let providers: Vec<&str> = outcome
        .attempts
        .iter()
        .map(|a| a.provider.as_str())
        .collect();
    assert_eq!(
        providers,
        vec!["ollama", "lmstudio"],
        "groq must be skipped"
    );
}

#[test]
fn circuit_breaker_opens_after_threshold_and_cools_down() {
    let policy = FailoverPolicy {
        breaker_failure_threshold: 2,
        breaker_cooldown_secs: 60,
        ..Default::default()
    };
    let (mut router, _journal) = router_with(
        policy,
        vec![
            StubStep::Fail(RouterError::RateLimited),
            StubStep::Fail(RouterError::RateLimited),
            StubStep::Deltas(vec!["late".to_owned()], Usage::default()),
        ],
        vec![
            StubStep::Deltas(vec!["lm1".to_owned()], Usage::default()),
            StubStep::Deltas(vec!["lm2".to_owned()], Usage::default()),
            StubStep::Deltas(vec!["lm3".to_owned()], Usage::default()),
        ],
        vec![],
    );
    // two failures open the breaker
    let _ = router.route("a", &TaskSpec::chat(100), &request());
    let _ = router.route("b", &TaskSpec::chat(100), &request());
    assert_eq!(router.breaker_state("ollama"), Some(BreakerState::Open));
    // next route skips the open breaker and goes to lmstudio
    let outcome = router.route("c", &TaskSpec::chat(100), &request()).unwrap();
    let providers: Vec<&str> = outcome
        .attempts
        .iter()
        .map(|a| a.provider.as_str())
        .collect();
    assert_eq!(providers, vec!["ollama", "lmstudio"]);
    assert_eq!(outcome.attempts[0].error, Some("circuit_open"));
    // after cooldown the breaker is half-open and allows a probe
    router.set_now(1_700_000_000 + 61);
    assert_eq!(router.breaker_state("ollama"), Some(BreakerState::HalfOpen));
}

#[test]
fn quota_exhaustion_blocks_provider_in_lookup() {
    let (mut router, _journal) = router_with(
        FailoverPolicy::default(),
        vec![StubStep::Deltas(vec!["x".to_owned()], Usage::default())],
        vec![StubStep::Deltas(vec!["y".to_owned()], Usage::default())],
        vec![],
    );
    router.set_quota(
        "ollama",
        QuotaTracker::new(QuotaLimits {
            tokens_per_hour: Some(0),
            requests_per_day: None,
            daily_cost_usd: None,
        }),
    );
    let outcome = router
        .route("req-5", &TaskSpec::chat(100), &request())
        .unwrap();
    assert_eq!(
        outcome.decision.provider, "lmstudio",
        "exhausted local skipped"
    );
}

#[test]
fn cost_budget_blocks_finish_when_cap_hit() {
    let (mut router, _journal) = router_with(
        FailoverPolicy::default(),
        vec![StubStep::Deltas(vec!["x".to_owned()], Usage::default())],
        vec![],
        vec![],
    );
    router.set_budget(0.01);
    router.set_price(
        "ollama",
        "llama-local",
        Price {
            input_per_million: 1_000_000.0,
            output_per_million: 0.0,
        },
    );
    let outcome = router
        .route("req-6", &TaskSpec::chat(100), &request())
        .unwrap();
    let usage = Usage {
        prompt_tokens: 1_000_000,
        completion_tokens: 0,
    };
    let task = TaskSpec::chat(100);
    let err = router
        .finish(
            &RouteContext {
                request_id: "req-6",
                task: &task,
                decision: &outcome.decision,
            },
            &outcome.attempts,
            usage,
            true,
            std::time::Instant::now(),
        )
        .err()
        .unwrap();
    assert_eq!(err, RouterError::BudgetExceeded);
}

#[test]
fn cancel_token_type_is_shareable() {
    let token = CancelToken::new();
    let clone = token.clone();
    clone.cancel();
    assert!(token.is_cancelled());
}
