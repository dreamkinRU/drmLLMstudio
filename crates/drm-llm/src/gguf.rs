//! LLM-03 bounded header and metadata recognizer, not a full GGUF validator.
//! No file path handling, tensor parsing or model loading.
//! Untrusted model parsing still requires verified isolation.
use std::io::Read;

pub const HEADER_BYTES: usize = 24;
const MAX_TENSORS: u64 = 1_000_000;
const MAX_METADATA: u64 = 1_000_000;
const MAX_KEY_BYTES: u64 = 1_024;
const MAX_STRING_BYTES: u64 = 1_024 * 1_024;
const MAX_ARRAY_ELEMENTS: u64 = 1_000_000;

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

#[derive(Clone, Debug, PartialEq)]
pub enum MetadataValue {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    F32(f32),
    Bool(bool),
    String(String),
    U64(u64),
    I64(i64),
    F64(f64),
    Array(Vec<MetadataValue>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MetadataError {
    Truncated,
    InvalidUtf8,
    InvalidKey,
    UnsupportedValueType,
    ExcessiveLength,
    ExcessiveCount,
    NestedArray,
}

fn read_u32(reader: &mut impl Read) -> Result<u32, MetadataError> {
    let mut bytes = [0u8; 4];
    reader
        .read_exact(&mut bytes)
        .map_err(|_| MetadataError::Truncated)?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_u64(reader: &mut impl Read) -> Result<u64, MetadataError> {
    let mut bytes = [0u8; 8];
    reader
        .read_exact(&mut bytes)
        .map_err(|_| MetadataError::Truncated)?;
    Ok(u64::from_le_bytes(bytes))
}

fn read_string(reader: &mut impl Read, max: u64) -> Result<String, MetadataError> {
    let length = read_u64(reader)?;
    if length == 0 || length > max {
        return Err(MetadataError::ExcessiveLength);
    }
    let mut bytes = vec![0u8; length as usize];
    reader
        .read_exact(&mut bytes)
        .map_err(|_| MetadataError::Truncated)?;
    String::from_utf8(bytes).map_err(|_| MetadataError::InvalidUtf8)
}

fn read_scalar(reader: &mut impl Read, value_type: u32) -> Result<MetadataValue, MetadataError> {
    Ok(match value_type {
        0 => MetadataValue::U8({
            let mut b = [0u8; 1];
            reader
                .read_exact(&mut b)
                .map_err(|_| MetadataError::Truncated)?;
            b[0]
        }),
        1 => MetadataValue::I8({
            let mut b = [0u8; 1];
            reader
                .read_exact(&mut b)
                .map_err(|_| MetadataError::Truncated)?;
            b[0] as i8
        }),
        2 => MetadataValue::U16(u16::from_le_bytes({
            let mut b = [0u8; 2];
            reader
                .read_exact(&mut b)
                .map_err(|_| MetadataError::Truncated)?;
            b
        })),
        3 => MetadataValue::I16(i16::from_le_bytes({
            let mut b = [0u8; 2];
            reader
                .read_exact(&mut b)
                .map_err(|_| MetadataError::Truncated)?;
            b
        })),
        4 => MetadataValue::U32(read_u32(reader)?),
        5 => MetadataValue::I32(read_u32(reader)? as i32),
        6 => MetadataValue::F32(f32::from_le_bytes({
            let mut b = [0u8; 4];
            reader
                .read_exact(&mut b)
                .map_err(|_| MetadataError::Truncated)?;
            b
        })),
        7 => MetadataValue::Bool({
            let mut b = [0u8; 1];
            reader
                .read_exact(&mut b)
                .map_err(|_| MetadataError::Truncated)?;
            match b[0] {
                0 => false,
                1 => true,
                _ => return Err(MetadataError::UnsupportedValueType),
            }
        }),
        8 => MetadataValue::String(read_string(reader, MAX_STRING_BYTES)?),
        10 => MetadataValue::U64(read_u64(reader)?),
        11 => MetadataValue::I64(read_u64(reader)? as i64),
        12 => MetadataValue::F64(f64::from_le_bytes({
            let mut b = [0u8; 8];
            reader
                .read_exact(&mut b)
                .map_err(|_| MetadataError::Truncated)?;
            b
        })),
        _ => return Err(MetadataError::UnsupportedValueType),
    })
}

fn read_value(reader: &mut impl Read, value_type: u32) -> Result<MetadataValue, MetadataError> {
    if value_type == 9 {
        let element_type = read_u32(reader)?;
        if element_type == 9 {
            return Err(MetadataError::NestedArray);
        }
        let count = read_u64(reader)?;
        if count > MAX_ARRAY_ELEMENTS {
            return Err(MetadataError::ExcessiveCount);
        }
        let mut elements = Vec::with_capacity(count.min(1024) as usize);
        for _ in 0..count {
            elements.push(read_scalar(reader, element_type)?);
        }
        return Ok(MetadataValue::Array(elements));
    }
    read_scalar(reader, value_type)
}

/// Reads exactly `header.metadata_count` bounded key/value entries after a header.
/// A successful parse does NOT prove file validity; tensor data is not touched.
pub fn inspect_metadata(
    reader: &mut impl Read,
    header: &Header,
) -> Result<Vec<(String, MetadataValue)>, MetadataError> {
    let mut entries = Vec::with_capacity(header.metadata_count.min(1024) as usize);
    for _ in 0..header.metadata_count {
        let key = read_string(reader, MAX_KEY_BYTES)?;
        if key.is_empty() || !key.chars().all(|c| !c.is_control()) {
            return Err(MetadataError::InvalidKey);
        }
        let value_type = read_u32(reader)?;
        let value = read_value(reader, value_type)?;
        entries.push((key, value));
    }
    Ok(entries)
}

/// Inspect the architecture without loading tensors or retaining tokenizer arrays.
/// Limit the probe to 8 MiB; unusual metadata ordering is reported as unknown.
pub fn inspect_architecture(reader: &mut impl Read) -> Result<Option<String>, MetadataError> {
    let header = inspect_header(reader).map_err(|_| MetadataError::Truncated)?;
    let mut bounded = reader.take(8 * 1024 * 1024);
    for _ in 0..header.metadata_count.min(4096) {
        let key = read_string(&mut bounded, MAX_KEY_BYTES)?;
        let kind = read_u32(&mut bounded)?;
        if key == "general.architecture" {
            if kind != 8 {
                return Err(MetadataError::UnsupportedValueType);
            }
            return read_string(&mut bounded, MAX_STRING_BYTES).map(Some);
        }
        // Stop before potentially large tokenizer arrays; architecture normally precedes them.
        if kind == 9 {
            return Ok(None);
        }
        read_scalar(&mut bounded, kind)?;
    }
    Ok(None)
}

/// Read the optional human-readable GGUF model name with a bounded probe.
pub fn inspect_name(reader: &mut impl Read) -> Result<Option<String>, MetadataError> {
    let header = inspect_header(reader).map_err(|_| MetadataError::Truncated)?;
    let mut bounded = reader.take(8 * 1024 * 1024);
    for _ in 0..header.metadata_count.min(4096) {
        let key = read_string(&mut bounded, MAX_KEY_BYTES)?;
        let kind = read_u32(&mut bounded)?;
        if key == "general.name" {
            if kind != 8 {
                return Err(MetadataError::UnsupportedValueType);
            }
            return read_string(&mut bounded, MAX_STRING_BYTES).map(Some);
        }
        // Stop before potentially large tokenizer arrays; name normally precedes them.
        if kind == 9 {
            return Ok(None);
        }
        read_scalar(&mut bounded, kind)?;
    }
    Ok(None)
}

pub fn is_projector_architecture(architecture: &str) -> bool {
    matches!(
        architecture.to_ascii_lowercase().as_str(),
        "clip" | "mmproj"
    )
}

// Skip bounded metadata arrays without allocating their contents.
fn skip_metadata_array(reader: &mut impl Read) -> Result<(), MetadataError> {
    let kind = read_u32(reader)?;
    let count = read_u64(reader)?;
    if count > MAX_ARRAY_ELEMENTS {
        return Err(MetadataError::ExcessiveCount);
    }
    for _ in 0..count {
        if kind == 8 {
            let length = read_u64(reader)?;
            if length > MAX_STRING_BYTES {
                return Err(MetadataError::ExcessiveLength);
            }
            if std::io::copy(&mut reader.take(length), &mut std::io::sink())
                .map_err(|_| MetadataError::Truncated)?
                != length
            {
                return Err(MetadataError::Truncated);
            }
        } else {
            read_scalar(reader, kind)?;
        }
    }
    Ok(())
}

/// Read scalar context metadata before tokenizer arrays, with bounded I/O.
pub fn inspect_context_length(reader: &mut impl Read, architecture: &str) -> Option<u64> {
    let header = inspect_header(reader).ok()?;
    let mut bounded = reader.take(8 * 1024 * 1024);
    let target = format!("{architecture}.context_length");
    for _ in 0..header.metadata_count.min(4096) {
        let key = read_string(&mut bounded, MAX_KEY_BYTES).ok()?;
        let kind = read_u32(&mut bounded).ok()?;
        if kind == 9 {
            return None;
        }
        let value = read_scalar(&mut bounded, kind).ok()?;
        if key == target {
            return match value {
                MetadataValue::U32(v) if v > 0 => Some(u64::from(v)),
                MetadataValue::U64(v) if v > 0 => Some(v),
                _ => None,
            };
        }
    }
    None
}

/// Bounded scalar model metadata. Missing or unsupported fields remain unknown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelParameters {
    pub context_length: Option<u64>,
    pub layers: Option<u64>,
    pub embedding_length: Option<u64>,
    pub attention_heads: Option<u64>,
    pub kv_heads: Option<u64>,
    pub key_length: Option<u64>,
    pub value_length: Option<u64>,
    pub file_type: Option<u64>,
    pub parameter_count: Option<u64>,
}

pub fn inspect_model_parameters(reader: &mut impl Read, architecture: &str) -> ModelParameters {
    let mut result = ModelParameters::default();
    let Ok(header) = inspect_header(reader) else {
        return result;
    };
    let mut bounded = reader.take(8 * 1024 * 1024);
    let prefix = format!("{architecture}.");
    for _ in 0..header.metadata_count.min(4096) {
        let Ok(key) = read_string(&mut bounded, MAX_KEY_BYTES) else {
            break;
        };
        let Ok(kind) = read_u32(&mut bounded) else {
            break;
        };
        if kind == 9 {
            if skip_metadata_array(&mut bounded).is_err() {
                break;
            }
            continue;
        }
        let Ok(value) = read_scalar(&mut bounded, kind) else {
            break;
        };
        let number = match value {
            MetadataValue::U32(v) => u64::from(v),
            MetadataValue::U64(v) => v,
            _ => continue,
        };
        if key == "general.file_type" {
            result.file_type = Some(number);
            continue;
        }
        if number == 0 {
            continue;
        }
        if key == "general.parameter_count" {
            result.parameter_count = Some(number);
            continue;
        }
        match key.strip_prefix(&prefix) {
            Some("context_length") => result.context_length = Some(number),
            Some("block_count") => result.layers = Some(number),
            Some("embedding_length") => result.embedding_length = Some(number),
            Some("attention.head_count") => result.attention_heads = Some(number),
            Some("attention.head_count_kv") => result.kv_heads = Some(number),
            Some("attention.key_length") => result.key_length = Some(number),
            Some("attention.value_length") => result.value_length = Some(number),
            _ => {}
        }
    }
    result
}

/// Estimate conventional attention KV storage (not recurrent or hybrid state).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KvGeometry {
    pub layers: u64,
    pub kv_heads: u64,
    pub key_length: u64,
    pub value_length: u64,
}

impl KvGeometry {
    /// Excludes allocator padding, graph buffers and recurrent state.
    pub fn bytes_per_token(self, bytes_per_element: u64) -> Option<u64> {
        if [
            self.layers,
            self.kv_heads,
            self.key_length,
            self.value_length,
            bytes_per_element,
        ]
        .contains(&0)
        {
            return None;
        }
        self.key_length
            .checked_add(self.value_length)?
            .checked_mul(self.kv_heads)?
            .checked_mul(self.layers)?
            .checked_mul(bytes_per_element)
    }

    pub fn context_for_budget(
        self,
        budget: u64,
        limit: u64,
        bytes_per_element: u64,
    ) -> Option<u64> {
        Some((budget / self.bytes_per_token(bytes_per_element)?).min(limit))
    }
}

#[cfg(test)]
mod architecture_tests {
    use super::*;

    #[test]
    fn scalar_model_parameters_are_architecture_specific() {
        let entries = [
            ("qwen3.block_count", 32u32),
            ("qwen3.context_length", 32768),
            ("qwen3.attention.head_count", 32),
            ("qwen3.attention.head_count_kv", 8),
            ("qwen3.embedding_length", 4096),
            ("llama.block_count", 99),
            ("general.file_type", 0),
        ];
        let mut bytes = b"GGUF".to_vec();
        bytes.extend(3u32.to_le_bytes());
        bytes.extend(1u64.to_le_bytes());
        bytes.extend((entries.len() as u64).to_le_bytes());
        for (key, value) in entries {
            bytes.extend((key.len() as u64).to_le_bytes());
            bytes.extend(key.as_bytes());
            bytes.extend(4u32.to_le_bytes());
            bytes.extend(value.to_le_bytes());
        }
        let p = inspect_model_parameters(&mut bytes.as_slice(), "qwen3");
        assert_eq!(p.layers, Some(32));
        assert_eq!(p.context_length, Some(32768));
        assert_eq!(p.attention_heads, Some(32));
        assert_eq!(p.kv_heads, Some(8));
        assert_eq!(p.embedding_length, Some(4096));
        assert_eq!(p.file_type, Some(0));
        assert_eq!(p.key_length, None);
    }

    #[test]
    fn bounded_array_skip_preserves_following_scalar_metadata() {
        let mut bytes = b"GGUF".to_vec();
        bytes.extend(3u32.to_le_bytes());
        bytes.extend(1u64.to_le_bytes());
        bytes.extend(2u64.to_le_bytes());
        let key = b"tokenizer.ggml.tokens";
        bytes.extend((key.len() as u64).to_le_bytes());
        bytes.extend(key);
        bytes.extend(9u32.to_le_bytes()); // array
        bytes.extend(8u32.to_le_bytes()); // string elements
        bytes.extend(2u64.to_le_bytes());
        for token in [b"hi".as_slice(), b"bye".as_slice()] {
            bytes.extend((token.len() as u64).to_le_bytes());
            bytes.extend(token);
        }
        let key = b"qwen3.context_length";
        bytes.extend((key.len() as u64).to_le_bytes());
        bytes.extend(key);
        bytes.extend(4u32.to_le_bytes());
        bytes.extend(32768u32.to_le_bytes());
        let params = inspect_model_parameters(&mut bytes.as_slice(), "qwen3");
        assert_eq!(params.context_length, Some(32768));
    }

    #[test]
    fn bounded_array_skip_rejects_truncated_string_data() {
        let mut bytes = b"GGUF".to_vec();
        bytes.extend(3u32.to_le_bytes());
        bytes.extend(1u64.to_le_bytes());
        bytes.extend(2u64.to_le_bytes());
        let key = b"tokenizer.ggml.tokens";
        bytes.extend((key.len() as u64).to_le_bytes());
        bytes.extend(key);
        bytes.extend(9u32.to_le_bytes());
        bytes.extend(8u32.to_le_bytes());
        bytes.extend(1u64.to_le_bytes());
        bytes.extend(128u64.to_le_bytes()); // truncated payload
        bytes.extend(b"short");
        let params = inspect_model_parameters(&mut bytes.as_slice(), "qwen3");
        assert_eq!(params.context_length, None);
    }

    #[test]
    fn kv_budget_is_bounded() {
        let geometry = KvGeometry {
            layers: 32,
            kv_heads: 8,
            key_length: 128,
            value_length: 128,
        };
        assert_eq!(geometry.bytes_per_token(2), Some(131_072));
        assert_eq!(geometry.context_for_budget(1 << 30, 4096, 2), Some(4096));
        assert_eq!(geometry.context_for_budget(1 << 30, 32768, 2), Some(8192));
        assert_eq!(geometry.bytes_per_token(0), None);
    }

    #[test]
    fn recognizes_projector_metadata() {
        let mut bytes = b"GGUF".to_vec();
        bytes.extend(3u32.to_le_bytes());
        bytes.extend(1u64.to_le_bytes());
        bytes.extend(1u64.to_le_bytes());
        bytes.extend(20u64.to_le_bytes());
        bytes.extend(b"general.architecture");
        bytes.extend(8u32.to_le_bytes());
        bytes.extend(4u64.to_le_bytes());
        bytes.extend(b"clip");
        let architecture = inspect_architecture(&mut bytes.as_slice())
            .unwrap()
            .unwrap();
        assert!(is_projector_architecture(&architecture));
        assert!(!is_projector_architecture("qwen3"));
    }
}
