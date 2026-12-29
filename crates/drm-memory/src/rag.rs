//! RAG provenance: links retrieval events to the memory entries they
//! surfaced, and entries to their source documents. Audit data only;
//! no generation or authorization semantics.

use crate::types::{valid_id, MemoryError, MemoryResult};
use serde::{Deserialize, Serialize};

pub const MAX_RETRIEVAL_ENTRY_IDS: usize = 256;
pub const MAX_QUERY_LEN: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct RetrievalRecord {
    pub id: String,
    pub query: String,
    pub entry_ids: Vec<String>,
    pub created_at_unix_ms: u64,
}

impl RetrievalRecord {
    pub fn new(
        id: &str,
        query: &str,
        entry_ids: Vec<String>,
        created_at_unix_ms: u64,
    ) -> MemoryResult<Self> {
        if !valid_id(id)
            || query.is_empty()
            || query.len() > MAX_QUERY_LEN
            || entry_ids.len() > MAX_RETRIEVAL_ENTRY_IDS
            || entry_ids.iter().any(|entry_id| !valid_id(entry_id))
        {
            return Err(MemoryError::InvalidInput);
        }
        Ok(Self {
            id: id.to_string(),
            query: query.to_string(),
            entry_ids,
            created_at_unix_ms,
        })
    }
}

/// Answers "which retrievals surfaced entry X" for provenance audits.
pub fn retrievals_for_entry<'a>(
    records: &'a [RetrievalRecord],
    entry_id: &str,
) -> Vec<&'a RetrievalRecord> {
    records
        .iter()
        .filter(|record| record.entry_ids.iter().any(|id| id == entry_id))
        .collect()
}
