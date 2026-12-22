//! In-process deny-default policy baseline. Transport must authenticate callers;
//! this crate is not an OS sandbox, broker, secret vault, or durable replay ledger.
#![forbid(unsafe_code)]

mod engine;
mod request;

pub use engine::{Authorization, ChallengeId, Decision, Grant, PolicyEngine, PolicyError};
pub use request::{Action, Scope};

#[cfg(test)]
mod tests;
