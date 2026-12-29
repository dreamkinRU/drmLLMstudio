use crate::error::CapabilityError;
use crate::provenance::ProvenanceRecord;
use crate::registry::valid_id;
use crate::scope::ScopeSet;
use serde::{Deserialize, Serialize};

pub const PLUGIN_FORMAT: &str = "drmplugin";
pub const PLUGIN_VERSION: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub name: String,
    pub summary: String,
    /// Capabilities the plugin needs; the loader only admits granted ones.
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub scopes: ScopeSet,
    pub entry: String,
    pub provenance: ProvenanceRecord,
}

/// Parse and validate a plugin manifest. Untrusted input: wrong format,
/// wrong version, unknown fields or malformed JSON are rejected.
pub fn parse_plugin_manifest(raw: &str) -> Result<PluginManifest, CapabilityError> {
    if raw.len() > crate::MAX_MANIFEST_BYTES {
        return Err(CapabilityError::InvalidManifest("oversized".into()));
    }
    let manifest: PluginManifest = serde_json::from_str(raw)
        .map_err(|e| CapabilityError::InvalidManifest(format!("json:{e}")))?;
    if manifest.format != PLUGIN_FORMAT {
        return Err(CapabilityError::InvalidManifest("format".into()));
    }
    if manifest.version != PLUGIN_VERSION {
        return Err(CapabilityError::UnsupportedVersion);
    }
    if !valid_id(&manifest.id) {
        return Err(CapabilityError::InvalidId(manifest.id));
    }
    if manifest.name.trim().is_empty() || manifest.name.len() > 80 {
        return Err(CapabilityError::InvalidManifest("name".into()));
    }
    if manifest.entry.is_empty() || manifest.entry.contains("..") {
        return Err(CapabilityError::InvalidManifest("entry".into()));
    }
    if manifest.capabilities.is_empty() {
        return Err(CapabilityError::InvalidManifest(
            "capabilities required".into(),
        ));
    }
    Ok(manifest)
}
