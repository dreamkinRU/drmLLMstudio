//! Per-provider quota (tokens/requests windows) and the daily cost budget.
//!
//! Port of drmAIcu `core/router/quota.py` + `core/quota/ledger.py` semantics:
//! hour/day windows in whole UTC epochs, hard-stop with explicit codes, and
//! NO silent fallback to paid tiers. All clocks are injected (`now` param).

use crate::error::RouterError;
use crate::provider::Usage;

pub const TOKENS_HOUR_EXHAUSTED: &str = "tokens_hour_exhausted";
pub const REQ_DAY_EXHAUSTED: &str = "req_day_exhausted";
pub const DAILY_COST_CAP_EXCEEDED: &str = "daily_cost_cap_exceeded";

pub const HOUR_SECS: u64 = 3600;
pub const DAY_SECS: u64 = 86400;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QuotaLimits {
    pub tokens_per_hour: Option<u64>,
    pub requests_per_day: Option<u64>,
    /// Daily cost cap in USD; also enforced through [`CostBudget`].
    pub daily_cost_usd: Option<f64>,
}

/// Token/request counters per provider with UTC hour/day windows.
/// The tracker never resets a window implicitly on read: all methods take `now`.
#[derive(Clone, Debug, Default)]
pub struct QuotaTracker {
    pub limits: QuotaLimits,
    hour_window: u64,
    hour_tokens: u64,
    hour_requests: u64,
    day_window: u64,
    day_tokens: u64,
    day_requests: u64,
    day_cost_usd: f64,
}

impl QuotaTracker {
    pub fn new(limits: QuotaLimits) -> Self {
        Self {
            limits,
            ..Self::default()
        }
    }

    fn reset_windows(&mut self, now: u64) {
        let hour = now / HOUR_SECS;
        if hour != self.hour_window {
            self.hour_window = hour;
            self.hour_tokens = 0;
            self.hour_requests = 0;
        }
        let day = now / DAY_SECS;
        if day != self.day_window {
            self.day_window = day;
            self.day_tokens = 0;
            self.day_requests = 0;
            self.day_cost_usd = 0.0;
        }
    }

    pub fn remaining_tokens_hour(&mut self, now: u64) -> Option<u64> {
        self.reset_windows(now);
        self.limits
            .tokens_per_hour
            .map(|limit| limit.saturating_sub(self.hour_tokens))
    }

    pub fn remaining_requests_day(&mut self, now: u64) -> Option<u64> {
        self.reset_windows(now);
        self.limits
            .requests_per_day
            .map(|limit| limit.saturating_sub(self.day_requests))
    }

    /// Hard-stop consume: returns a classified [`RouterError::QuotaExhausted`]
    /// when any limit is hit; otherwise accumulates. Never silently degrades.
    pub fn consume(
        &mut self,
        now: u64,
        tokens: u64,
        requests: u64,
        cost_usd: f64,
    ) -> Result<(), RouterError> {
        self.reset_windows(now);
        if let Some(limit) = self.limits.tokens_per_hour {
            if self.hour_tokens + tokens > limit {
                return Err(RouterError::QuotaExhausted(TOKENS_HOUR_EXHAUSTED));
            }
        }
        if let Some(limit) = self.limits.requests_per_day {
            if self.day_requests + requests > limit {
                return Err(RouterError::QuotaExhausted(REQ_DAY_EXHAUSTED));
            }
        }
        if let Some(cap) = self.limits.daily_cost_usd {
            if self.day_cost_usd + cost_usd > cap {
                return Err(RouterError::QuotaExhausted(DAILY_COST_CAP_EXCEEDED));
            }
        }
        self.hour_tokens += tokens;
        self.hour_requests += requests;
        self.day_tokens += tokens;
        self.day_requests += requests;
        self.day_cost_usd += cost_usd;
        Ok(())
    }
}

/// Price per million tokens for a model on a provider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    pub input_per_million: f64,
    pub output_per_million: f64,
}

pub fn cost_usd(price: &Price, usage: &Usage) -> f64 {
    (usage.prompt_tokens as f64 * price.input_per_million
        + usage.completion_tokens as f64 * price.output_per_million)
        / 1_000_000.0
}

/// Daily cost budget across all providers (settings `quota.day_cost`).
#[derive(Clone, Debug)]
pub struct CostBudget {
    pub limit_usd: f64,
    spent_usd: f64,
}

impl CostBudget {
    pub fn new(limit_usd: f64) -> Self {
        Self {
            limit_usd,
            spent_usd: 0.0,
        }
    }

    pub fn spent_usd(&self) -> f64 {
        self.spent_usd
    }

    pub fn remaining_usd(&self) -> f64 {
        (self.limit_usd - self.spent_usd).max(0.0)
    }

    /// Record spend; hard-stops with [`RouterError::BudgetExceeded`] past the cap.
    pub fn record(&mut self, usd: f64) -> Result<(), RouterError> {
        if usd < 0.0 || !usd.is_finite() {
            return Err(RouterError::InvalidConfig("negative_cost"));
        }
        if self.spent_usd + usd > self.limit_usd {
            return Err(RouterError::BudgetExceeded);
        }
        self.spent_usd += usd;
        Ok(())
    }
}
