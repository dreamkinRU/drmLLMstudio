#![forbid(unsafe_code)]
//! drm-router — provider adapters, routing matrix, failover with circuit
//! breakers, quota/cost accounting and a redacted routing journal.
//!
//! WP A4 (issue #513). Audit of the drmAIcu source (read-only, github.com/dreamkinRU/drmAIcu):
//! - `core/router/triggers.py` — ADR-12 §12.1: the ONLY cloud failover trigger is HTTP 429
//!   (quota/rate-limit); no heuristics on timeout/5xx/abort. Unknown errors are never quota
//!   (fail-closed classification).
//! - `core/providers_profile.py` — ADR-09: local-first is hard default; cloud requires
//!   explicit opt-in (`allow_cloud`); local servers probed for health, cloud never pinged.
//! - `core/router/failover.py` — chain local -> cloud free -> cloud paid, max_hops 3,
//!   per-hop circuit breaker with 60 s cooldown; paid cloud only via explicit consent.
//! - `core/router/quota.py` + `core/quota/ledger.py` — per-provider token/request windows
//!   (hour/day, UTC), hard-stop on exhaustion with explicit codes, NO silent fallback to paid;
//!   rate-limit headers refresh remaining; error audit windows.
//! - `core/router/matrix.py` — capability matrix task x model with success-rate/latency stats,
//!   in-memory lookup, local-first scoring.
//! - SEC-02: API keys live only in env/OS credential store; every journal/log path redacts them
//!   (`credentials::Secret`, `journal` scrubbing); journals store counters only.
//!
//! This crate is transport-agnostic: adapters are stub contracts, no real network calls and
//! no real keys. All clocks are injectable for deterministic tests.

pub mod circuit;
pub mod credentials;
pub mod error;
pub mod failover;
pub mod journal;
pub mod matrix;
pub mod provider;
pub mod quota;
