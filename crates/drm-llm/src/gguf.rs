//! LLM-03 initial fixed header recognizer, not a full GGUF validator.
//! No file path handling, metadata allocation, tensor parsing or model loading.
//! Untrusted model parsing still requires verified isolation.
use std::io::Read;

pub const HEADER_BYTES: usize = 24;
const MAX_TENSORS: u64 = 1_000_000;
const MAX_METADATA: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Header {
    pub version: u32,
    pub tensor_count: u64,
    pub metadata_count: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderError {
    Truncated,
    InvalidMagic,
    UnsupportedVersion,
    ExcessiveCount,
}

/// Accepts only little-endian v2/v3 headers. A match does NOT prove file validity.
pub fn inspect_header(reader: &mut impl Read) -> Result<Header, HeaderError> {
    let mut bytes = [0u8; HEADER_BYTES];
    reader
        .read_exact(&mut bytes)
        .map_err(|_| HeaderError::Truncated)?;
    if &bytes[..4] != b"GGUF" {
        return Err(HeaderError::InvalidMagic);
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| HeaderError::Truncated)?);
    if !matches!(version, 2 | 3) {
        return Err(HeaderError::UnsupportedVersion);
    }
    let tensor_count = u64::from_le_bytes(
        bytes[8..16]
            .try_into()
            .map_err(|_| HeaderError::Truncated)?,
    );
    let metadata_count = u64::from_le_bytes(
        bytes[16..24]
            .try_into()
            .map_err(|_| HeaderError::Truncated)?,
    );
    if tensor_count > MAX_TENSORS || metadata_count > MAX_METADATA {
        return Err(HeaderError::ExcessiveCount);
    }
    Ok(Header {
        version,
        tensor_count,
        metadata_count,
    })
}
