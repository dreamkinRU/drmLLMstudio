use crate::error::CapabilityError;
use crate::scope::ScopeSet;
use serde::{Deserialize, Serialize};

pub type GrantId = String;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantStatus {
    Active,
    Revoked,
    Expired,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub id: GrantId,
    pub capability_id: String,
    /// Must be a subset of the capability's declared scopes.
    pub scopes: ScopeSet,
    pub status: GrantStatus,
    pub granted_by: String,
    pub reason: String,
    pub issued_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_seq: Option<u64>,
}

impl Grant {
    pub fn new(
        id: GrantId,
        capability_id: String,
        scopes: ScopeSet,
        granted_by: String,
        reason: String,
        issued_seq: u64,
    ) -> Self {
        Self {
            id,
            capability_id,
            scopes,
            status: GrantStatus::Active,
            granted_by,
            reason,
            issued_seq,
            expires_seq: None,
        }
    }

    pub fn with_expiry(mut self, expires_seq: u64) -> Self {
        self.expires_seq = Some(expires_seq);
        self
    }

    pub fn revoke(&mut self) {
        if self.status == GrantStatus::Active {
            self.status = GrantStatus::Revoked;
        }
    }
}

/// A grant is effective at journal sequence `now_seq` only when it is active,
/// not revoked and not expired. Deny-default: anything else is inert.
pub fn effective_grant(grant: &Grant, now_seq: u64) -> Result<&Grant, CapabilityError> {
    match grant.status {
        GrantStatus::Revoked => Err(CapabilityError::GrantRevoked(grant.id.clone())),
        GrantStatus::Expired => Err(CapabilityError::GrantExpired(grant.id.clone())),
        GrantStatus::Active => {
            if let Some(expiry) = grant.expires_seq {
                if now_seq >= expiry {
                    return Err(CapabilityError::GrantExpired(grant.id.clone()));
                }
            }
            Ok(grant)
        }
    }
}

/// Full-access toggle contract. The state machine only allows explicit,
/// reasoned transitions; there is no implicit or silent grant.
///
/// Denied --request--> Requested --grant--> Granted --revoke--> Denied
/// Requested --deny--> Denied; Granted --revoke--> Denied.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "state", content = "details")]
pub enum FullAccessState {
    Denied,
    Requested {
        by: String,
        reason: String,
    },
    Granted {
        by: String,
        reason: String,
        journal_seq: u64,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct FullAccessToggle {
    pub state: FullAccessState,
    pub history_len: u64,
}

impl Default for FullAccessToggle {
    fn default() -> Self {
        Self::new()
    }
}

impl FullAccessToggle {
    pub fn new() -> Self {
        Self {
            state: FullAccessState::Denied,
            history_len: 0,
        }
    }

    pub fn is_granted(&self) -> bool {
        matches!(self.state, FullAccessState::Granted { .. })
    }

    pub fn request(&mut self, by: &str, reason: &str) -> Result<(), CapabilityError> {
        if self.is_granted() || matches!(self.state, FullAccessState::Requested { .. }) {
            return Err(CapabilityError::DeniedByPolicy(
                "full access already requested or granted".into(),
            ));
        }
        if reason.trim().is_empty() {
            return Err(CapabilityError::InvalidParams("reason required".into()));
        }
        self.state = FullAccessState::Requested {
            by: by.to_string(),
            reason: reason.to_string(),
        };
        self.history_len += 1;
        Ok(())
    }

    /// Granting requires a prior request and an explicit journal sequence.
    pub fn grant(&mut self, journal_seq: u64) -> Result<(), CapabilityError> {
        match &self.state {
            FullAccessState::Requested { by, reason } => {
                self.state = FullAccessState::Granted {
                    by: by.clone(),
                    reason: reason.clone(),
                    journal_seq,
                };
                self.history_len += 1;
                Ok(())
            }
            _ => Err(CapabilityError::InvalidTransitionState),
        }
    }

    pub fn deny(&mut self) -> Result<(), CapabilityError> {
        if !matches!(self.state, FullAccessState::Requested { .. }) {
            return Err(CapabilityError::InvalidTransitionState);
        }
        self.state = FullAccessState::Denied;
        self.history_len += 1;
        Ok(())
    }

    pub fn revoke(&mut self) -> Result<(), CapabilityError> {
        if !self.is_granted() {
            return Err(CapabilityError::InvalidTransitionState);
        }
        self.state = FullAccessState::Denied;
        self.history_len += 1;
        Ok(())
    }
}
