use crate::error::CapabilityError;
use crate::grant::{effective_grant, Grant};
use crate::journal::{Journal, JournalEvent};
use crate::plugin::PluginManifest;
use crate::provenance::{verify_provenance, ProvenancePolicy};
use crate::registry::Registry;
use crate::skill::SkillManifest;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedExtension {
    pub kind: &'static str,
    pub id: String,
    pub capabilities: Vec<String>,
    pub grant_ids: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoadDecision {
    Loaded(LoadedExtension),
    Rejected(String),
}

fn resolve_grants(
    registry: &Registry,
    grants: &[Grant],
    capabilities: &[String],
    now_seq: u64,
) -> Result<Vec<(String, String)>, CapabilityError> {
    let mut resolved = Vec::new();
    for capability_id in capabilities {
        let capability = registry.require(capability_id)?;
        let grant = grants
            .iter()
            .find(|g| {
                g.capability_id == *capability_id && g.status == crate::grant::GrantStatus::Active
            })
            .ok_or_else(|| CapabilityError::NotGranted(capability_id.clone()))?;
        let grant = effective_grant(grant, now_seq)?;
        if !grant.scopes.is_subset_of(&capability.scopes) {
            return Err(CapabilityError::DeniedByPolicy(format!(
                "{capability_id}: grant scopes exceed declared scopes"
            )));
        }
        resolved.push((capability_id.clone(), grant.id.clone()));
    }
    Ok(resolved)
}

/// Every scope an extension declares must be covered by the scopes of some
/// resolved grant. Deny-default: uncovered scopes reject the load.
fn scopes_covered(
    required: &crate::scope::ScopeSet,
    resolved: &[(String, String)],
    grants: &[Grant],
) -> bool {
    required.iter().all(|scope| {
        resolved.iter().any(|(capability_id, grant_id)| {
            grants.iter().any(|g| {
                g.id == *grant_id && g.capability_id == *capability_id && g.scopes.contains(scope)
            })
        })
    })
}

/// Load a plugin only when every required capability is known and covered
/// by an effective (active, unrevoked, unexpired) grant, and provenance
/// verifies. Otherwise reject and journal the rejection. Deny-default.
pub fn load_plugin(
    manifest: &PluginManifest,
    registry: &Registry,
    grants: &[Grant],
    journal: &mut Journal,
    provenance_policy: &ProvenancePolicy,
) -> LoadDecision {
    let attempt: Result<Vec<(String, String)>, CapabilityError> = (|| {
        verify_provenance(&manifest.provenance, provenance_policy, &manifest.id)?;
        let resolved =
            resolve_grants(registry, grants, &manifest.capabilities, journal.head_seq())?;
        if !scopes_covered(&manifest.scopes, &resolved, grants) {
            return Err(CapabilityError::DeniedByPolicy(format!(
                "{}: declared scopes not covered by grants",
                manifest.id
            )));
        }
        Ok(resolved)
    })();
    match attempt {
        Ok(resolved) => {
            journal.append(JournalEvent::ExtensionLoaded {
                kind: "plugin".into(),
                id: manifest.id.clone(),
            });
            LoadDecision::Loaded(LoadedExtension {
                kind: "plugin",
                id: manifest.id.clone(),
                capabilities: resolved.iter().map(|(c, _)| c.clone()).collect(),
                grant_ids: resolved.iter().map(|(_, g)| g.clone()).collect(),
            })
        }
        Err(error) => {
            journal.append(JournalEvent::ExtensionRejected {
                kind: "plugin".into(),
                id: manifest.id.clone(),
                reason: error.to_string(),
            });
            LoadDecision::Rejected(error.to_string())
        }
    }
}

/// Same admission rules for skills: every tool's `requires_capability` must
/// be granted and in-scope.
pub fn load_skill(
    manifest: &SkillManifest,
    registry: &Registry,
    grants: &[Grant],
    journal: &mut Journal,
) -> LoadDecision {
    let capabilities: Vec<String> = manifest
        .tools
        .iter()
        .map(|t| t.requires_capability.clone())
        .collect();
    let attempt = (|| -> Result<Vec<(String, String)>, CapabilityError> {
        let resolved = resolve_grants(registry, grants, &capabilities, journal.head_seq())?;
        for tool in &manifest.tools {
            if !scopes_covered(&tool.scopes, &resolved, grants) {
                return Err(CapabilityError::DeniedByPolicy(format!(
                    "{}: tool {} scopes not covered by grants",
                    manifest.id, tool.name
                )));
            }
        }
        Ok(resolved)
    })();
    match attempt {
        Ok(resolved) => {
            journal.append(JournalEvent::ExtensionLoaded {
                kind: "skill".into(),
                id: manifest.id.clone(),
            });
            LoadDecision::Loaded(LoadedExtension {
                kind: "skill",
                id: manifest.id.clone(),
                capabilities: resolved.iter().map(|(c, _)| c.clone()).collect(),
                grant_ids: resolved.iter().map(|(_, g)| g.clone()).collect(),
            })
        }
        Err(error) => {
            journal.append(JournalEvent::ExtensionRejected {
                kind: "skill".into(),
                id: manifest.id.clone(),
                reason: error.to_string(),
            });
            LoadDecision::Rejected(error.to_string())
        }
    }
}
