//! Per-provider circuit breaker (drmAIcu failover.py: cooldown 60 s, per-hop).

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

#[derive(Clone, Debug)]
pub struct CircuitBreaker {
    state: BreakerState,
    consecutive_failures: u32,
    opened_at: u64,
    pub failure_threshold: u32,
    pub cooldown_secs: u64,
}

impl CircuitBreaker {
    pub fn new(failure_threshold: u32, cooldown_secs: u64) -> Self {
        Self {
            state: BreakerState::Closed,
            consecutive_failures: 0,
            opened_at: 0,
            failure_threshold,
            cooldown_secs,
        }
    }

    /// State at `now`: an Open breaker becomes HalfOpen after the cooldown.
    pub fn state(&self, now: u64) -> BreakerState {
        match self.state {
            BreakerState::Open if now >= self.opened_at + self.cooldown_secs => {
                BreakerState::HalfOpen
            }
            other => other,
        }
    }

    pub fn allow_request(&self, now: u64) -> bool {
        !matches!(self.state(now), BreakerState::Open)
    }

    pub fn record_failure(&mut self, now: u64) {
        self.consecutive_failures += 1;
        if self.consecutive_failures >= self.failure_threshold {
            self.state = BreakerState::Open;
            self.opened_at = now;
        }
    }

    pub fn record_success(&mut self) {
        self.state = BreakerState::Closed;
        self.consecutive_failures = 0;
    }
}
