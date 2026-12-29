use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CapabilityError {
    UnknownCapability(String),
    UnknownScope(String),
    DuplicateCapability(String),
    InvalidId(String),
    InvalidParams(String),
    NotGranted(String),
    GrantRevoked(String),
    GrantExpired(String),
    InvalidManifest(String),
    UnsupportedVersion,
    DeniedByPolicy(String),
    InvalidJournalChain(u64),
    MissingProvenance(String),
    IsolationProofIncomplete(String),
    McpContract(String),
    Snapshot(String),
    InvalidTransitionState,
}

impl fmt::Display for CapabilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCapability(id) => write!(f, "capability.unknown:{id}"),
            Self::UnknownScope(s) => write!(f, "capability.unknown_scope:{s}"),
            Self::DuplicateCapability(id) => write!(f, "capability.duplicate:{id}"),
            Self::InvalidId(id) => write!(f, "capability.invalid_id:{id}"),
            Self::InvalidParams(msg) => write!(f, "capability.invalid_params:{msg}"),
            Self::NotGranted(id) => write!(f, "capability.not_granted:{id}"),
            Self::GrantRevoked(id) => write!(f, "capability.grant_revoked:{id}"),
            Self::GrantExpired(id) => write!(f, "capability.grant_expired:{id}"),
            Self::InvalidManifest(msg) => write!(f, "capability.invalid_manifest:{msg}"),
            Self::UnsupportedVersion => f.write_str("capability.unsupported_version"),
            Self::DeniedByPolicy(msg) => write!(f, "capability.denied_by_policy:{msg}"),
            Self::InvalidJournalChain(seq) => write!(f, "journal.invalid_chain:{seq}"),
            Self::MissingProvenance(id) => write!(f, "capability.missing_provenance:{id}"),
            Self::IsolationProofIncomplete(msg) => write!(f, "isolation.proof_incomplete:{msg}"),
            Self::McpContract(msg) => write!(f, "mcp.contract:{msg}"),
            Self::Snapshot(msg) => write!(f, "capability.snapshot:{msg}"),
            Self::InvalidTransitionState => f.write_str("capability.invalid_transition_state"),
        }
    }
}

impl std::error::Error for CapabilityError {}
