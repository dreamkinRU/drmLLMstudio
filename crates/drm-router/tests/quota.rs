//! Quota windows, token accounting and the daily cost budget.

use drm_router::error::RouterError;
use drm_router::provider::Usage;
use drm_router::quota::{
    cost_usd, CostBudget, Price, QuotaLimits, QuotaTracker, DAILY_COST_CAP_EXCEEDED, DAY_SECS,
    HOUR_SECS, REQ_DAY_EXHAUSTED, TOKENS_HOUR_EXHAUSTED,
};

#[test]
fn hour_window_resets_on_boundary() {
    let mut tracker = QuotaTracker::new(QuotaLimits {
        tokens_per_hour: Some(100),
        requests_per_day: None,
        daily_cost_usd: None,
    });
    tracker.consume(0, 60, 1, 0.0).unwrap();
    assert_eq!(tracker.remaining_tokens_hour(0), Some(40));
    tracker.consume(0, 50, 1, 0.0).err().unwrap();
    // next hour window resets the counter
    tracker.consume(HOUR_SECS, 100, 1, 0.0).unwrap();
    assert_eq!(tracker.remaining_tokens_hour(HOUR_SECS), Some(0));
}

#[test]
fn day_window_resets_on_utc_day_boundary() {
    let mut tracker = QuotaTracker::new(QuotaLimits {
        tokens_per_hour: None,
        requests_per_day: Some(2),
        daily_cost_usd: None,
    });
    tracker.consume(10, 0, 1, 0.0).unwrap();
    tracker.consume(10, 0, 1, 0.0).unwrap();
    let err = tracker.consume(10, 0, 1, 0.0).err().unwrap();
    assert_eq!(err, RouterError::QuotaExhausted(REQ_DAY_EXHAUSTED));
    tracker.consume(DAY_SECS + 10, 0, 2, 0.0).unwrap();
    assert_eq!(tracker.remaining_requests_day(DAY_SECS + 10), Some(0));
}

#[test]
fn hard_stop_codes_are_explicit_no_silent_paid_fallback() {
    let mut tokens = QuotaTracker::new(QuotaLimits {
        tokens_per_hour: Some(10),
        requests_per_day: None,
        daily_cost_usd: None,
    });
    assert_eq!(
        tokens.consume(0, 11, 1, 0.0).err().unwrap(),
        RouterError::QuotaExhausted(TOKENS_HOUR_EXHAUSTED)
    );
    let mut cost = QuotaTracker::new(QuotaLimits {
        tokens_per_hour: None,
        requests_per_day: None,
        daily_cost_usd: Some(1.0),
    });
    assert_eq!(
        cost.consume(0, 0, 1, 1.5).err().unwrap(),
        RouterError::QuotaExhausted(DAILY_COST_CAP_EXCEEDED)
    );
}

#[test]
fn cost_budget_hard_stops_past_cap() {
    let mut budget = CostBudget::new(2.0);
    budget.record(1.5).unwrap();
    assert_eq!(budget.remaining_usd(), 0.5);
    assert_eq!(
        budget.record(0.6).err().unwrap(),
        RouterError::BudgetExceeded
    );
    budget.record(0.5).unwrap();
    assert_eq!(budget.spent_usd(), 2.0);
    assert_eq!(
        budget.record(0.01).err().unwrap(),
        RouterError::BudgetExceeded
    );
    assert_eq!(
        budget.record(-1.0).err().unwrap(),
        RouterError::InvalidConfig("negative_cost")
    );
}

#[test]
fn price_computes_usd_from_usage() {
    let price = Price {
        input_per_million: 0.15,
        output_per_million: 0.60,
    };
    let usage = Usage {
        prompt_tokens: 1_000_000,
        completion_tokens: 500_000,
    };
    assert!((cost_usd(&price, &usage) - 0.45).abs() < 1e-9);
}
