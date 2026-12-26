//! Bounded reference registration from an already broker-opened file.
//! Content evidence is not executable trust, full GGUF validation, or a load permit.
use crate::gguf::{inspect_header, Header, HEADER_BYTES};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_MODELS: usize = 256;
const MAX_MODEL_BYTES: u64 = 512 * 1024 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelEvidence {
    pub id: String,
    pub bytes: u64,
    pub sha256: [u8; 32],
    pub header: Header,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistryError {
    InvalidFile,
    InvalidHeader,
    TooLarge,
    Changed,
    Cancelled,
    Io,
    Full,
    Missing,
}

pub fn inspect_file(file: &mut File, cancel: &AtomicBool) -> Result<ModelEvidence, RegistryError> {
    let before = file.metadata().map_err(|_| RegistryError::Io)?;
    if !before.is_file() || before.len() < HEADER_BYTES as u64 {
        return Err(RegistryError::InvalidFile);
    }
    if before.len() > MAX_MODEL_BYTES {
        return Err(RegistryError::TooLarge);
    }
    if cancel.load(Ordering::Acquire) {
        return Err(RegistryError::Cancelled);
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|_| RegistryError::Io)?;
    let header = inspect_header(file).map_err(|_| RegistryError::InvalidHeader)?;
    file.seek(SeekFrom::Start(0))
        .map_err(|_| RegistryError::Io)?;
    let mut sha = Sha256::new();
    let mut remaining = before.len();
    let mut buffer = [0u8; 64 * 1024];
    while remaining != 0 {
        if cancel.load(Ordering::Acquire) {
            return Err(RegistryError::Cancelled);
        }
        let count = remaining.min(buffer.len() as u64) as usize;
        let n = file
            .read(&mut buffer[..count])
            .map_err(|_| RegistryError::Io)?;
        if n == 0 {
            return Err(RegistryError::Changed);
        }
        sha.update(&buffer[..n]);
        remaining -= n as u64;
    }
    if file.read(&mut buffer[..1]).map_err(|_| RegistryError::Io)? != 0 {
        return Err(RegistryError::Changed);
    }
    let after = file.metadata().map_err(|_| RegistryError::Io)?;
    if before.len() != after.len() || before.modified().ok() != after.modified().ok() {
        return Err(RegistryError::Changed);
    }
    if cancel.load(Ordering::Acquire) {
        return Err(RegistryError::Cancelled);
    }
    let sha256: [u8; 32] = sha.finalize().into();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut id = String::with_capacity(64);
    for byte in sha256 {
        id.push(char::from(HEX[usize::from(byte >> 4)]));
        id.push(char::from(HEX[usize::from(byte & 15)]));
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|_| RegistryError::Io)?;
    Ok(ModelEvidence {
        id,
        bytes: before.len(),
        sha256,
        header,
    })
}

struct Entry {
    evidence: ModelEvidence,
    file: File,
}

/// In-memory reference catalog. No path strings, directory scan, file copies,
/// automatic loading or mutation. Durable registration and a protected broker
/// must be integrated separately. A caller must supply a trusted read-only handle.
#[derive(Default)]
pub struct ModelRegistry {
    entries: BTreeMap<String, Entry>,
}

impl ModelRegistry {
    pub fn register(
        &mut self,
        mut file: File,
        cancel: &AtomicBool,
    ) -> Result<ModelEvidence, RegistryError> {
        let evidence = inspect_file(&mut file, cancel)?;
        if let Some(entry) = self.entries.get(&evidence.id) {
            return Ok(entry.evidence.clone());
        }
        if self.entries.len() >= MAX_MODELS {
            return Err(RegistryError::Full);
        }
        self.entries.insert(
            evidence.id.clone(),
            Entry {
                evidence: evidence.clone(),
                file,
            },
        );
        Ok(evidence)
    }

    pub fn list(&self) -> impl Iterator<Item = &ModelEvidence> {
        self.entries.values().map(|entry| &entry.evidence)
    }

    pub fn forget(&mut self, id: &str) -> bool {
        self.entries.remove(id).is_some()
    }

    /// Rehash the same open handle immediately before preparing a load.
    /// No path is reopened; a later launcher must still pin actual file identity
    /// and prevent concurrent modification during parsing.
    pub fn revalidate(
        &mut self,
        id: &str,
        cancel: &AtomicBool,
    ) -> Result<ModelEvidence, RegistryError> {
        let entry = self.entries.get_mut(id).ok_or(RegistryError::Missing)?;
        let current = inspect_file(&mut entry.file, cancel)?;
        if current != entry.evidence {
            return Err(RegistryError::Changed);
        }
        Ok(current)
    }
}
