use crate::error::CapabilityError;
use crate::params::ParamSchema;
use crate::scope::{Scope, ScopeSet};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_ID_LEN: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityKind {
    Tool,
    Resource,
    McpTool,
    Skill,
    Plugin,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct Capability {
    pub id: String,
    pub kind: CapabilityKind,
    pub description: String,
    pub scopes: ScopeSet,
    #[serde(default)]
    pub params: Vec<ParamSchema>,
    /// Dangerous capabilities (execute/network/full access) require explicit
    /// grants and are flagged by the audit.
    #[serde(default)]
    pub dangerous: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditFinding {
    pub severity: Severity,
    pub capability: String,
    pub message: String,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}

/// Deny-default registry. Registration is the only way a capability exists;
/// unknown ids are errors everywhere else.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Registry {
    capabilities: BTreeMap<String, Capability>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, capability: Capability) -> Result<(), CapabilityError> {
        if !valid_id(&capability.id) {
            return Err(CapabilityError::InvalidId(capability.id));
        }
        if self.capabilities.contains_key(&capability.id) {
            return Err(CapabilityError::DuplicateCapability(capability.id));
        }
        if capability.dangerous && capability.scopes.is_empty() {
            return Err(CapabilityError::InvalidManifest(format!(
                "{}: dangerous capability must declare scopes",
                capability.id
            )));
        }
        self.capabilities.insert(capability.id.clone(), capability);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Capability> {
        self.capabilities.get(id)
    }

    pub fn require(&self, id: &str) -> Result<&Capability, CapabilityError> {
        self.get(id)
            .ok_or_else(|| CapabilityError::UnknownCapability(id.to_string()))
    }

    pub fn list(&self) -> Vec<&Capability> {
        self.capabilities.values().collect()
    }

    pub fn len(&self) -> usize {
        self.capabilities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.capabilities.is_empty()
    }

    /// A capability is callable only with a subset of its declared scopes.
    pub fn check_scopes(&self, id: &str, requested: &ScopeSet) -> Result<(), CapabilityError> {
        let capability = self.require(id)?;
        if !requested.is_subset_of(&capability.scopes) {
            let extra: Vec<Scope> = requested
                .iter()
                .filter(|s| !capability.scopes.contains(*s))
                .collect();
            return Err(CapabilityError::DeniedByPolicy(format!(
                "{id}: scopes not declared: {}",
                extra
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            )));
        }
        Ok(())
    }
}

/// Audit the registry itself: dangerous capabilities must be scoped, every
/// capability must declare at least one scope, ids must be valid.
pub fn audit_registry(registry: &Registry) -> Vec<AuditFinding> {
    let mut findings = Vec::new();
    for capability in registry.list() {
        if !valid_id(&capability.id) {
            findings.push(AuditFinding {
                severity: Severity::Error,
                capability: capability.id.clone(),
                message: "invalid id".into(),
            });
        }
        if capability.scopes.is_empty() {
            findings.push(AuditFinding {
                severity: if capability.dangerous {
                    Severity::Error
                } else {
                    Severity::Warning
                },
                capability: capability.id.clone(),
                message: if capability.dangerous {
                    "dangerous capability without scopes".into()
                } else {
                    "capability declares no scopes (deny-default)".into()
                },
            });
        }
        if capability.dangerous {
            findings.push(AuditFinding {
                severity: Severity::Warning,
                capability: capability.id.clone(),
                message: "dangerous capability requires explicit grant".into(),
            });
        }
    }
    findings
}
