//! Router error taxonomy and fail-closed HTTP status classification.
//!
//! Port of drmAIcu `core/router/quota.py::classify_response` (R-090): only an
//! explicit 429 makes a quota trigger; every unknown error is NOT quota.

use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RouterError {
    /// Quota hard-stop. Code is one of the constants in [`crate::quota`].
    QuotaExhausted(&'static str),
    AuthFailed,
    PaymentRequired,
    /// HTTP 429 — the only cloud failover trigger (ADR-12 §12.1).
    RateLimited,
    ServerError(u16),
    ProviderUnavailable,
    Timeout,
    Cancelled,
    BudgetExceeded,
    NoProviderAvailable,
    InvalidConfig(&'static str),
    JournalIo,
}

impl RouterError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::QuotaExhausted(code) => code,
            Self::AuthFailed => "auth_failed",
            Self::PaymentRequired => "payment_required",
            Self::RateLimited => "quota_429",
            Self::ServerError(_) => "server_error",
            Self::ProviderUnavailable => "provider_unavailable",
            Self::Timeout => "timeout",
            Self::Cancelled => "cancelled",
            Self::BudgetExceeded => "daily_cost_cap_exceeded",
            Self::NoProviderAvailable => "no_provider_available",
            Self::InvalidConfig(code) => code,
            Self::JournalIo => "journal_io",
        }
    }

    /// Cloud failover trigger: ONLY quota 429 (ADR-12 §12.1, variant A). No heuristics.
    pub fn is_quota_trigger(&self) -> bool {
        matches!(self, Self::RateLimited)
    }

    /// Local-hop triggers: 429 plus, when the policy opts in, health/timeout
    /// (drmAIcu R-091 `local_switch_triggers`, default strict 429-only).
    pub fn is_local_trigger(&self, extra_triggers_enabled: bool) -> bool {
        self.is_quota_trigger()
            || (extra_triggers_enabled && matches!(self, Self::ProviderUnavailable | Self::Timeout))
    }
}

impl fmt::Display for RouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::QuotaExhausted(code) => write!(f, "quota exhausted: {code}"),
            Self::AuthFailed => f.write_str("authentication failed (401)"),
            Self::PaymentRequired => f.write_str("payment required (402)"),
            Self::RateLimited => f.write_str("rate limited / quota 429"),
            Self::ServerError(status) => write!(f, "provider server error ({status})"),
            Self::ProviderUnavailable => f.write_str("provider unavailable"),
            Self::Timeout => f.write_str("provider timeout"),
            Self::Cancelled => f.write_str("generation cancelled"),
            Self::BudgetExceeded => f.write_str("daily cost budget exceeded"),
            Self::NoProviderAvailable => f.write_str("no provider available in chain"),
            Self::InvalidConfig(code) => write!(f, "invalid router config: {code}"),
            Self::JournalIo => f.write_str("routing journal write failed"),
        }
    }
}

impl std::error::Error for RouterError {}

/// Fail-closed classification of an HTTP status: unknown statuses map to
/// `ServerError` and are never treated as quota.
pub fn classify_status(status: u16) -> RouterError {
    match status {
        401 => RouterError::AuthFailed,
        402 => RouterError::PaymentRequired,
        429 => RouterError::RateLimited,
        other => RouterError::ServerError(other),
    }
}
