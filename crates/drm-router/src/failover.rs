//! Router: model-matrix decision + failover chain with per-hop circuit
//! breakers, quota/cost accounting and a redacted routing journal.
//!
//! Failover semantics (drmAIcu ADR-12/ADR-16, R-091): cloud hops switch ONLY on
//! 429; local hops additionally on health/timeout when the policy opts in;
//! `max_hops` caps the chain; `allow_cloud=false` keeps cloud out entirely.

use std::collections::HashMap;
use std::time::Instant;

use crate::circuit::CircuitBreaker;
use crate::error::RouterError;
use crate::journal::{scrub, AttemptRecord, JournalEntry, JournalSink, Outcome};
use crate::matrix::{Decision, Matrix, TaskSpec};
use crate::provider::{ChatRequest, ChatStream, ProviderAdapter, Usage};
use crate::quota::{cost_usd, CostBudget, Price, QuotaTracker};

#[derive(Clone, Debug)]
pub struct FailoverPolicy {
    /// ADR-09: local-first hard default; cloud only on explicit opt-in.
    pub allow_cloud: bool,
    /// drmAIcu default max_hops = 3.
    pub max_hops: usize,
    /// R-091 opt-in: local hops also fail over on unavailable/timeout.
    pub local_extra_triggers: bool,
    pub breaker_failure_threshold: u32,
    pub breaker_cooldown_secs: u64,
}

impl Default for FailoverPolicy {
    fn default() -> Self {
        Self {
            allow_cloud: false,
            max_hops: 3,
            local_extra_triggers: false,
            breaker_failure_threshold: 3,
            breaker_cooldown_secs: 60,
        }
    }
}

pub struct RouteOutcome {
    pub decision: Decision,
    pub attempts: Vec<AttemptRecord>,
    pub stream: ChatStream,
}

/// Bundles the routing inputs shared by journal writes.
pub struct RouteContext<'a> {
    pub request_id: &'a str,
    pub task: &'a TaskSpec,
    pub decision: &'a Decision,
}

pub struct Router {
    adapters: HashMap<String, Box<dyn ProviderAdapter>>,
    /// Failover chain order (provider ids), starting point is the decision.
    pub chain_order: Vec<String>,
    pub matrix: Matrix,
    pub quotas: HashMap<String, QuotaTracker>,
    pub prices: HashMap<(String, String), Price>,
    pub budget: CostBudget,
    breakers: HashMap<String, CircuitBreaker>,
    journal: Box<dyn JournalSink>,
    pub policy: FailoverPolicy,
    secrets: Vec<String>,
    now: u64,
}

impl Router {
    pub fn new(matrix: Matrix, journal: Box<dyn JournalSink>, policy: FailoverPolicy) -> Self {
        Self {
            adapters: HashMap::new(),
            chain_order: Vec::new(),
            matrix,
            quotas: HashMap::new(),
            prices: HashMap::new(),
            budget: CostBudget::new(0.0),
            breakers: HashMap::new(),
            journal,
            policy,
            secrets: Vec::new(),
            now: 0,
        }
    }

    /// Injectable clock (unix seconds) for deterministic tests.
    pub fn set_now(&mut self, now: u64) {
        self.now = now;
    }

    pub fn set_budget(&mut self, limit_usd: f64) {
        self.budget = CostBudget::new(limit_usd);
    }

    pub fn add_adapter(&mut self, adapter: Box<dyn ProviderAdapter>) {
        let profile = adapter.profile();
        if let Some(secret) = &profile.credential {
            self.secrets.push(secret.expose().to_owned());
        }
        let id = profile.id.clone();
        self.quotas.entry(id.clone()).or_default();
        self.breakers.entry(id.clone()).or_insert_with(|| {
            CircuitBreaker::new(
                self.policy.breaker_failure_threshold,
                self.policy.breaker_cooldown_secs,
            )
        });
        if !self.chain_order.contains(&id) {
            self.chain_order.push(id.clone());
        }
        self.adapters.insert(id, adapter);
    }

    pub fn set_quota(&mut self, provider: &str, tracker: QuotaTracker) {
        self.quotas.insert(provider.to_owned(), tracker);
    }

    pub fn set_price(&mut self, provider: &str, model: &str, price: Price) {
        self.prices
            .insert((provider.to_owned(), model.to_owned()), price);
    }

    pub fn breaker_state(&self, provider: &str) -> Option<crate::circuit::BreakerState> {
        self.breakers.get(provider).map(|b| b.state(self.now))
    }

    fn quota_ok(&mut self, provider: &str) -> bool {
        match self.quotas.get_mut(provider) {
            Some(tracker) => {
                tracker
                    .remaining_tokens_hour(self.now)
                    .map(|r| r > 0)
                    .unwrap_or(true)
                    && tracker
                        .remaining_requests_day(self.now)
                        .map(|r| r > 0)
                        .unwrap_or(true)
            }
            None => true,
        }
    }

    fn hops_from(&self, decision: &Decision) -> Vec<String> {
        let start = self
            .chain_order
            .iter()
            .position(|id| id == &decision.provider)
            .unwrap_or(0);
        self.chain_order
            .iter()
            .skip(start)
            .take(self.policy.max_hops)
            .filter(|id| {
                // ADR-09: with allow_cloud=false cloud hops are outside the chain.
                self.policy.allow_cloud
                    || self
                        .adapters
                        .get(*id)
                        .map(|a| a.profile().tier == crate::provider::Tier::Local)
                        .unwrap_or(true)
            })
            .cloned()
            .collect()
    }

    /// Route one request: matrix decision, then failover chain. Returns the
    /// stream of the first hop that accepts the request.
    pub fn route(
        &mut self,
        request_id: &str,
        task: &TaskSpec,
        request: &ChatRequest,
    ) -> Result<RouteOutcome, RouterError> {
        let started = Instant::now();
        let chain = self.chain_order.clone();
        let mut quota_ok: HashMap<String, bool> = HashMap::new();
        for id in &chain {
            quota_ok.insert(id.clone(), self.quota_ok(id));
        }
        let decision = self
            .matrix
            .lookup(
                task,
                self.policy.allow_cloud,
                &|p| *quota_ok.get(p).unwrap_or(&true),
                None,
            )
            .ok_or(RouterError::NoProviderAvailable)?;
        let mut attempts: Vec<AttemptRecord> = Vec::new();
        for provider in self.hops_from(&decision) {
            let is_local = self
                .adapters
                .get(&provider)
                .map(|a| a.profile().tier == crate::provider::Tier::Local)
                .unwrap_or(false);
            let breaker = self
                .breakers
                .get_mut(&provider)
                .ok_or(RouterError::InvalidConfig("missing_breaker"))?;
            if !breaker.allow_request(self.now) {
                attempts.push(AttemptRecord {
                    provider: provider.clone(),
                    ok: false,
                    error: Some("circuit_open"),
                });
                continue;
            }
            let adapter = self
                .adapters
                .get(&provider)
                .ok_or(RouterError::InvalidConfig("missing_adapter"))?;
            match adapter.stream_chat(request, &crate::provider::CancelToken::new()) {
                Ok(stream) => {
                    attempts.push(AttemptRecord {
                        provider: provider.clone(),
                        ok: true,
                        error: None,
                    });
                    self.breakers
                        .get_mut(&provider)
                        .ok_or(RouterError::InvalidConfig("missing_breaker"))?
                        .record_success();
                    return Ok(RouteOutcome {
                        decision,
                        attempts,
                        stream,
                    });
                }
                Err(err) => {
                    let code = err.code();
                    attempts.push(AttemptRecord {
                        provider: provider.clone(),
                        ok: false,
                        error: Some(code),
                    });
                    self.breakers
                        .get_mut(&provider)
                        .ok_or(RouterError::InvalidConfig("missing_breaker"))?
                        .record_failure(self.now);
                    let trigger = if is_local {
                        err.is_local_trigger(self.policy.local_extra_triggers)
                    } else {
                        err.is_quota_trigger()
                    };
                    if trigger {
                        continue;
                    }
                    self.write_journal(
                        &RouteContext {
                            request_id,
                            task,
                            decision: &decision,
                        },
                        Outcome::Failed,
                        &attempts,
                        Usage::default(),
                        0.0,
                        started,
                    );
                    return Err(err);
                }
            }
        }
        self.write_journal(
            &RouteContext {
                request_id,
                task,
                decision: &decision,
            },
            Outcome::NoProvider,
            &attempts,
            Usage::default(),
            0.0,
            started,
        );
        Err(RouterError::NoProviderAvailable)
    }

    /// Accounting after a stream finished (or failed mid-flight). Updates
    /// quota, cost budget, matrix stats and appends the journal entry.
    pub fn finish(
        &mut self,
        ctx: &RouteContext,
        attempts: &[AttemptRecord],
        usage: Usage,
        ok: bool,
        started: Instant,
    ) -> Result<(), RouterError> {
        let decision = ctx.decision;
        let latency_ms = started.elapsed().as_millis() as u64;
        let price = self
            .prices
            .get(&(decision.provider.clone(), decision.model.clone()))
            .copied();
        let cost = price.map(|p| cost_usd(&p, &usage)).unwrap_or(0.0);
        if let Some(tracker) = self.quotas.get_mut(&decision.provider) {
            tracker.consume(self.now, usage.total_tokens(), 1, cost)?;
        }
        self.budget.record(cost)?;
        self.matrix.record_result(
            &decision.provider,
            &decision.model,
            ok,
            latency_ms,
            usage.total_tokens(),
        );
        let outcome = if ok {
            Outcome::Completed
        } else {
            Outcome::Failed
        };
        self.write_journal(ctx, outcome, attempts, usage, cost, started);
        Ok(())
    }

    fn write_journal(
        &mut self,
        ctx: &RouteContext,
        outcome: Outcome,
        attempts: &[AttemptRecord],
        usage: Usage,
        cost_usd: f64,
        started: Instant,
    ) {
        let entry = JournalEntry {
            ts: self.now,
            request_id: ctx.request_id.to_owned(),
            task: ctx.task.kind,
            model: ctx.decision.model.clone(),
            provider: Some(ctx.decision.provider.clone()),
            outcome,
            attempts: attempts.to_vec(),
            latency_ms: started.elapsed().as_millis() as u64,
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            cost_usd,
        };
        let secret_refs: Vec<&str> = self.secrets.iter().map(String::as_str).collect();
        let line = scrub(&entry.to_json_line(), &secret_refs);
        let _ = self.journal.append(&line);
    }
}
