use crate::error::CapabilityError;
use crate::grant::{FullAccessToggle, Grant};
use serde::{Deserialize, Serialize};

pub const STORE_FORMAT: &str = "drmcapability";
pub const STORE_VERSION: u32 = 1;
pub const MAX_SNAPSHOT_BYTES: usize = 256 * 1024;

/// Host-provided persistence port, mirroring the SkinStorage pattern: the
/// crate never touches a filesystem or DOM itself. Load failures are treated
/// as "no saved state"; save failures are best-effort at the call site.
pub trait GrantStore {
    fn load(&self) -> Option<String>;
    fn save(&mut self, raw: &str);
}

/// Versioned, deny-unknown-fields snapshot of the security state.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct StoreSnapshot {
    pub format: String,
    pub version: u32,
    /// Contracts version this snapshot was written against.
    pub contracts_version: String,
    pub grants: Vec<Grant>,
    pub full_access: FullAccessToggle,
    pub journal_head: u64,
}

pub fn serialize_snapshot(
    grants: &[Grant],
    full_access: &FullAccessToggle,
    journal_head: u64,
) -> String {
    serde_json::to_string(&StoreSnapshot {
        format: STORE_FORMAT.to_string(),
        version: STORE_VERSION,
        contracts_version: drm_contracts::CONTRACT_VERSION.to_string(),
        grants: grants.to_vec(),
        full_access: full_access.clone(),
        journal_head,
    })
    .expect("snapshot serialization is infallible")
}

/// Stored state is untrusted input: wrong format, wrong version, unknown
/// fields, oversized payloads or malformed JSON are rejected wholesale.
pub fn parse_snapshot(raw: &str) -> Result<StoreSnapshot, CapabilityError> {
    if raw.is_empty() || raw.len() > MAX_SNAPSHOT_BYTES {
        return Err(CapabilityError::Snapshot("size".into()));
    }
    let snapshot: StoreSnapshot =
        serde_json::from_str(raw).map_err(|e| CapabilityError::Snapshot(format!("json:{e}")))?;
    if snapshot.format != STORE_FORMAT {
        return Err(CapabilityError::Snapshot("format".into()));
    }
    if snapshot.version != STORE_VERSION {
        return Err(CapabilityError::UnsupportedVersion);
    }
    drm_contracts::validate_version(&snapshot.contracts_version)
        .map_err(|_| CapabilityError::UnsupportedVersion)?;
    Ok(snapshot)
}

/// Grants referencing capabilities that the registry does not know are
/// rejected; the snapshot may not be replayed against a changed registry.
pub fn validate_snapshot_against_registry(
    snapshot: &StoreSnapshot,
    registry: &crate::registry::Registry,
) -> Result<(), CapabilityError> {
    for grant in &snapshot.grants {
        let capability = registry.require(&grant.capability_id)?;
        if !grant.scopes.is_subset_of(&capability.scopes) {
            return Err(CapabilityError::Snapshot(format!(
                "grant {} exceeds scopes of {}",
                grant.id, grant.capability_id
            )));
        }
        if grant.issued_seq > snapshot.journal_head {
            return Err(CapabilityError::Snapshot(format!(
                "grant {} issued after journal head",
                grant.id
            )));
        }
    }
    Ok(())
}
