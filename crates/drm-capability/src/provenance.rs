use crate::error::CapabilityError;
use serde::{Deserialize, Serialize};

/// Provenance record for plugins, skills, models and other artifacts.
/// The digest is format-checked (SHA-256-shaped hex) but the crate does not
/// recompute artifact hashes; signature verification is the host's job.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct ProvenanceRecord {
    pub source: String,
    pub digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    pub signed_by: String,
    pub fetched_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct ProvenancePolicy {
    pub require_signature: bool,
    #[serde(default)]
    pub allowed_sources: Vec<String>,
}

impl Default for ProvenancePolicy {
    fn default() -> Self {
        Self {
            require_signature: true,
            allowed_sources: Vec::new(),
        }
    }
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

pub fn verify_provenance(
    record: &ProvenanceRecord,
    policy: &ProvenancePolicy,
    artifact_id: &str,
) -> Result<(), CapabilityError> {
    if record.source.is_empty() || record.signed_by.is_empty() {
        return Err(CapabilityError::MissingProvenance(format!(
            "{artifact_id}: empty source or signer"
        )));
    }
    if !policy.allowed_sources.is_empty() && !policy.allowed_sources.contains(&record.source) {
        return Err(CapabilityError::MissingProvenance(format!(
            "{artifact_id}: source '{}' not allowed",
            record.source
        )));
    }
    if !valid_digest(&record.digest) {
        return Err(CapabilityError::MissingProvenance(format!(
            "{artifact_id}: digest must be 64 lowercase hex chars"
        )));
    }
    if policy.require_signature && record.signature.is_none() {
        return Err(CapabilityError::MissingProvenance(format!(
            "{artifact_id}: signature required"
        )));
    }
    Ok(())
}
