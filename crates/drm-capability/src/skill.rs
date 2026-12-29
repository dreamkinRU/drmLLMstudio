use crate::error::CapabilityError;
use crate::params::ParamSchema;
use crate::registry::valid_id;
use crate::scope::ScopeSet;
use serde::{Deserialize, Serialize};

pub const SKILL_FORMAT: &str = "drmskill";
pub const SKILL_VERSION: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct SkillTool {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub params: Vec<ParamSchema>,
    pub requires_capability: String,
    #[serde(default)]
    pub scopes: ScopeSet,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct SkillManifest {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tools: Vec<SkillTool>,
}

/// Parse and validate a skill manifest (`.drmskill` JSON). Untrusted input.
pub fn parse_skill_manifest(raw: &str) -> Result<SkillManifest, CapabilityError> {
    if raw.len() > crate::MAX_MANIFEST_BYTES {
        return Err(CapabilityError::InvalidManifest("oversized".into()));
    }
    let skill: SkillManifest = serde_json::from_str(raw)
        .map_err(|e| CapabilityError::InvalidManifest(format!("json:{e}")))?;
    if skill.format != SKILL_FORMAT {
        return Err(CapabilityError::InvalidManifest("format".into()));
    }
    if skill.version != SKILL_VERSION {
        return Err(CapabilityError::UnsupportedVersion);
    }
    if !valid_id(&skill.id) {
        return Err(CapabilityError::InvalidId(skill.id));
    }
    if skill.name.trim().is_empty() || skill.name.len() > 80 {
        return Err(CapabilityError::InvalidManifest("name".into()));
    }
    for tool in &skill.tools {
        if !valid_id(&tool.name) || !valid_id(&tool.requires_capability) {
            return Err(CapabilityError::InvalidManifest(format!(
                "tool id: {}",
                tool.name
            )));
        }
        if tool.scopes.is_empty() {
            return Err(CapabilityError::InvalidManifest(format!(
                "tool {} must declare scopes",
                tool.name
            )));
        }
    }
    Ok(skill)
}
