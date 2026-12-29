//! Capability / security / extension contracts (WP A5, wave 2).
//!
//! Deny-default capability registry, typed parameters, grant lifecycle
//! (including the full-access toggle contract), persistence snapshot,
//! append-only journal, plugin/skill manifests, a loader that only admits
//! granted extensions, MCP client/server contracts, Windows isolation as a
//! *verifiable contract only* and provenance records.
//!
//! This crate is NOT an OS sandbox, broker, secret vault or transport.
//! Windows isolation is expressed as data + pure verification; enforcement
//! stays with the host/OS. No `unsafe` anywhere.
#![forbid(unsafe_code)]

/// Upper bound for untrusted plugin/skill manifest payloads.
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;

mod error;
mod grant;
mod isolation;
mod journal;
mod loader;
mod mcp;
mod params;
mod persistence;
mod plugin;
mod provenance;
mod registry;
mod scope;
mod skill;

pub use error::CapabilityError;
pub use grant::{
    FullAccessState, FullAccessToggle, Grant, GrantId, GrantStatus, effective_grant,
};
pub use isolation::{
    verify_pre_resume, GpuPolicy, IsolationContract, IsolationRequest, JobLimits,
    NetworkPolicy, PreResumeProof,
};
pub use journal::{Journal, JournalEntry, JournalEvent, JOURNAL_HASH_NOTE};
pub use loader::{load_plugin, load_skill, LoadDecision, LoadedExtension};
pub use mcp::{
    call_allowed, validate_client_against_server, validate_server_contract, McpClientContract,
    McpMessage, McpServerContract, McpToolSpec,
};
pub use params::{
    param_bool, param_i64, param_str, validate_params, ParamSchema, ParamType, ParamValue,
    TypedParams,
};
pub use persistence::{
    parse_snapshot, serialize_snapshot, validate_snapshot_against_registry, GrantStore,
    StoreSnapshot, STORE_FORMAT, STORE_VERSION,
};
pub use plugin::{parse_plugin_manifest, PluginManifest};
pub use provenance::{verify_provenance, ProvenancePolicy, ProvenanceRecord};
pub use registry::{audit_registry, AuditFinding, Capability, CapabilityKind, Registry};
pub use scope::{Scope, ScopeSet};
pub use skill::{parse_skill_manifest, SkillManifest, SkillTool};
