//! Bounded SQLite worker; one connection owns writes. Candidate, not a complete domain schema.
#![forbid(unsafe_code)]

mod db;
mod types;
mod worker;

pub use types::{
    GenerationRecord, HistoryEntry, Receipt, StorageError, StorageResult, Terminal, Write,
};
pub use worker::StorageWorker;

#[cfg(test)]
mod tests;
