//! drm-memory — scoped memory contract, local inverted index, embeddings
//! interface and RAG provenance. Candidate domain crate; no transport,
//! no authorization, no shared-storage migrations.
#![forbid(unsafe_code)]

pub mod embeddings;
pub mod index;
pub mod rag;
pub mod retention;
pub mod store;
pub mod transfer;
pub mod types;

pub use types::{
    ContentType, MemoryEntry, MemoryError, MemoryResult, MemoryScope, MemorySource, Provenance,
};
