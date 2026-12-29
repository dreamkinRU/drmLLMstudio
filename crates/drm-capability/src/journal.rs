use crate::error::CapabilityError;
use crate::grant::GrantId;
use serde::{Deserialize, Serialize};

/// The journal hash chain is an integrity aid (monotonic sequence + FNV-1a
/// chained hash over the canonical entry). It is NOT a cryptographic
/// signature; authenticity comes from provenance records and the host store.
pub const JOURNAL_HASH_NOTE: &str =
    "integrity chain only (seq + fnv1a64), not a cryptographic signature";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "event", content = "data")]
pub enum JournalEvent {
    GrantIssued {
        grant_id: GrantId,
        capability_id: String,
    },
    GrantRevoked {
        grant_id: GrantId,
    },
    AccessDenied {
        capability_id: String,
        reason: String,
    },
    FullAccessRequested {
        by: String,
        reason: String,
    },
    FullAccessGranted {
        by: String,
        journal_seq: u64,
    },
    FullAccessDenied,
    FullAccessRevoked,
    CapabilityCalled {
        capability_id: String,
        params_digest: String,
        outcome: String,
    },
    ExtensionLoaded {
        kind: String,
        id: String,
    },
    ExtensionRejected {
        kind: String,
        id: String,
        reason: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntry {
    pub seq: u64,
    pub event: JournalEvent,
    pub prev_hash: u64,
    pub hash: u64,
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn entry_hash(seq: u64, prev_hash: u64, event: &JournalEvent) -> u64 {
    let canonical = serde_json::to_string(&event).expect("JournalEvent is always serializable");
    let mut bytes = seq.to_le_bytes().to_vec();
    bytes.extend_from_slice(&prev_hash.to_le_bytes());
    bytes.extend_from_slice(canonical.as_bytes());
    fnv1a64(&bytes)
}

/// Append-only journal. Entries are chained; `verify` recomputes the chain.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Journal {
    entries: Vec<JournalEntry>,
}

impl Journal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append(&mut self, event: JournalEvent) -> JournalEntry {
        let prev_hash = self.entries.last().map(|e| e.hash).unwrap_or(0);
        let seq = self.entries.len() as u64 + 1;
        let hash = entry_hash(seq, prev_hash, &event);
        let entry = JournalEntry {
            seq,
            event,
            prev_hash,
            hash,
        };
        self.entries.push(entry.clone());
        entry
    }

    pub fn head_seq(&self) -> u64 {
        self.entries.len() as u64
    }

    pub fn entries(&self) -> &[JournalEntry] {
        &self.entries
    }

    pub fn verify(&self) -> Result<(), CapabilityError> {
        let mut prev_hash = 0u64;
        for (index, entry) in self.entries.iter().enumerate() {
            let expected_seq = index as u64 + 1;
            if entry.seq != expected_seq {
                return Err(CapabilityError::InvalidJournalChain(entry.seq));
            }
            if entry.prev_hash != prev_hash {
                return Err(CapabilityError::InvalidJournalChain(entry.seq));
            }
            if entry.hash != entry_hash(entry.seq, entry.prev_hash, &entry.event) {
                return Err(CapabilityError::InvalidJournalChain(entry.seq));
            }
            prev_hash = entry.hash;
        }
        Ok(())
    }
}
