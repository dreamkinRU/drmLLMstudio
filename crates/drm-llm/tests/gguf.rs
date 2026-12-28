use drm_llm::gguf::*;
use std::io::Cursor;

fn header(version: u32, tensors: u64, metadata: u64) -> Vec<u8> {
    let mut bytes = b"GGUF".to_vec();
    bytes.extend_from_slice(&version.to_le_bytes());
    bytes.extend_from_slice(&tensors.to_le_bytes());
    bytes.extend_from_slice(&metadata.to_le_bytes());
    bytes
}

#[test]
fn fixed_header_only() {
    let mut bytes = header(3, 12, 4);
    bytes.extend_from_slice(b"not parsed");
    let mut cursor = Cursor::new(bytes);
    assert_eq!(
        inspect_header(&mut cursor),
        Ok(Header {
            version: 3,
            tensor_count: 12,
            metadata_count: 4
        })
    );
    assert_eq!(cursor.position(), HEADER_BYTES as u64);
}

#[test]
fn version_and_magic_checks() {
    assert_eq!(
        inspect_header(&mut Cursor::new(header(1, 1, 1))),
        Err(HeaderError::UnsupportedVersion)
    );
    let mut bytes = header(3, 1, 1);
    bytes[0] = 0;
    assert_eq!(
        inspect_header(&mut Cursor::new(bytes)),
        Err(HeaderError::InvalidMagic)
    );
}

#[test]
fn rejects_truncated_and_excessive_counts() {
    assert_eq!(
        inspect_header(&mut Cursor::new(b"GGUF")),
        Err(HeaderError::Truncated)
    );
    assert_eq!(
        inspect_header(&mut Cursor::new(header(3, u64::MAX, 1))),
        Err(HeaderError::ExcessiveCount)
    );
    assert_eq!(
        inspect_header(&mut Cursor::new(header(3, 1, u64::MAX))),
        Err(HeaderError::ExcessiveCount)
    );
}

fn put_string(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
    bytes.extend_from_slice(value.as_bytes());
}

fn string_entry(key: &str, value: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    put_string(&mut bytes, key);
    bytes.extend_from_slice(&8u32.to_le_bytes());
    put_string(&mut bytes, value);
    bytes
}

fn typed_entry(key: &str, value_type: u32, value: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    put_string(&mut bytes, key);
    bytes.extend_from_slice(&value_type.to_le_bytes());
    bytes.extend_from_slice(value);
    bytes
}

fn synthetic_gguf(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = header(3, 0, entries.len() as u64);
    for entry in entries {
        bytes.extend_from_slice(entry);
    }
    bytes
}

fn parse_metadata(bytes: Vec<u8>) -> Result<Vec<(String, MetadataValue)>, MetadataError> {
    let mut cursor = Cursor::new(bytes);
    let header = inspect_header(&mut cursor).unwrap();
    inspect_metadata(&mut cursor, &header)
}

#[test]
fn metadata_scalar_entries_roundtrip() {
    let bytes = synthetic_gguf(&[
        string_entry("general.architecture", "llama"),
        typed_entry("general.layer_count", 4, &24u32.to_le_bytes()),
        typed_entry("rope.freq_base", 6, &10000.0f32.to_le_bytes()),
        typed_entry("some.flag", 7, &[1u8]),
        typed_entry("some.big", 10, &u64::MAX.to_le_bytes()),
    ]);
    let entries = parse_metadata(bytes).unwrap();
    assert_eq!(entries.len(), 5);
    assert_eq!(entries[0].0, "general.architecture");
    assert_eq!(entries[0].1, MetadataValue::String("llama".into()));
    assert_eq!(entries[1].1, MetadataValue::U32(24));
    assert_eq!(entries[2].1, MetadataValue::F32(10000.0));
    assert_eq!(entries[3].1, MetadataValue::Bool(true));
    assert_eq!(entries[4].1, MetadataValue::U64(u64::MAX));
}

#[test]
fn metadata_string_array_roundtrip() {
    let mut entry = Vec::new();
    put_string(&mut entry, "tokenizer.tokens");
    entry.extend_from_slice(&9u32.to_le_bytes());
    entry.extend_from_slice(&8u32.to_le_bytes());
    entry.extend_from_slice(&3u64.to_le_bytes());
    for token in ["<s>", "hello", "мир"] {
        put_string(&mut entry, token);
    }
    let entries = parse_metadata(synthetic_gguf(&[entry])).unwrap();
    assert_eq!(
        entries[0].1,
        MetadataValue::Array(vec![
            MetadataValue::String("<s>".into()),
            MetadataValue::String("hello".into()),
            MetadataValue::String("мир".into()),
        ])
    );
}

#[test]
fn metadata_rejects_malformed_inputs() {
    let mut bad_utf8 = Vec::new();
    put_string(&mut bad_utf8, "key");
    bad_utf8.extend_from_slice(&8u32.to_le_bytes());
    bad_utf8.extend_from_slice(&2u64.to_le_bytes());
    bad_utf8.extend_from_slice(&[0xff, 0xfe]);
    assert_eq!(
        parse_metadata(synthetic_gguf(&[bad_utf8])).map(|_| ()),
        Err(MetadataError::InvalidUtf8)
    );

    assert_eq!(
        parse_metadata(synthetic_gguf(&[typed_entry("key", 42, &[0u8; 8])])).map(|_| ()),
        Err(MetadataError::UnsupportedValueType)
    );

    let mut nested = Vec::new();
    put_string(&mut nested, "key");
    nested.extend_from_slice(&9u32.to_le_bytes());
    nested.extend_from_slice(&9u32.to_le_bytes());
    assert_eq!(
        parse_metadata(synthetic_gguf(&[nested])).map(|_| ()),
        Err(MetadataError::NestedArray)
    );

    let mut huge = Vec::new();
    put_string(&mut huge, "key");
    huge.extend_from_slice(&8u32.to_le_bytes());
    huge.extend_from_slice(&(2 * 1024 * 1024u64).to_le_bytes());
    assert_eq!(
        parse_metadata(synthetic_gguf(&[huge])).map(|_| ()),
        Err(MetadataError::ExcessiveLength)
    );

    let mut truncated = typed_entry("key", 4, &1u32.to_le_bytes());
    truncated.truncate(truncated.len() - 2);
    assert_eq!(
        parse_metadata(synthetic_gguf(&[truncated])).map(|_| ()),
        Err(MetadataError::Truncated)
    );
}

#[test]
fn projector_architecture_matching_is_exact_and_ascii_case_insensitive() {
    for architecture in ["clip", "CLIP", "Clip", "mmproj", "MMPROJ", "MmPrOj"] {
        assert!(is_projector_architecture(architecture), "{architecture}");
    }
    for architecture in [
        "",
        " clip",
        "clip ",
        "mmproj-v2",
        "clip.cpp",
        "qwen3-clip",
        "CLİP",
        "qwen3",
    ] {
        assert!(!is_projector_architecture(architecture), "{architecture}");
    }
}

#[test]
fn projector_architecture_after_scalars_stops_before_tokenizer_array() {
    let mut tokenizer = Vec::new();
    put_string(&mut tokenizer, "tokenizer.ggml.tokens");
    tokenizer.extend_from_slice(&9u32.to_le_bytes());
    tokenizer.extend_from_slice(&8u32.to_le_bytes());
    tokenizer.extend_from_slice(&1u64.to_le_bytes());
    put_string(&mut tokenizer, "<image>");
    let tokenizer_bytes = tokenizer.len();
    let bytes = synthetic_gguf(&[
        string_entry("general.name", "recorded-projector"),
        typed_entry("clip.vision.block_count", 4, &24u32.to_le_bytes()),
        string_entry("general.architecture", "mmproj"),
        tokenizer,
    ]);
    let total_bytes = bytes.len();
    let mut cursor = Cursor::new(bytes);

    assert_eq!(
        inspect_architecture(&mut cursor),
        Ok(Some("mmproj".into()))
    );
    assert_eq!(cursor.position(), (total_bytes - tokenizer_bytes) as u64);
}

#[test]
fn projector_architecture_after_tokenizer_array_remains_unknown() {
    let mut tokenizer = Vec::new();
    put_string(&mut tokenizer, "tokenizer.ggml.tokens");
    tokenizer.extend_from_slice(&9u32.to_le_bytes());
    tokenizer.extend_from_slice(&8u32.to_le_bytes());
    tokenizer.extend_from_slice(&1u64.to_le_bytes());
    put_string(&mut tokenizer, "<image>");
    let bytes = synthetic_gguf(&[
        tokenizer,
        string_entry("general.architecture", "clip"),
    ]);
    let total_bytes = bytes.len();
    let mut cursor = Cursor::new(bytes);

    assert_eq!(inspect_architecture(&mut cursor), Ok(None));
    assert!(cursor.position() < total_bytes as u64);
}

#[test]
fn projector_architecture_rejects_wrong_type_and_truncated_value() {
    let wrong_type = typed_entry("general.architecture", 4, &3u32.to_le_bytes());
    assert_eq!(
        inspect_architecture(&mut Cursor::new(synthetic_gguf(&[wrong_type]))),
        Err(MetadataError::UnsupportedValueType)
    );

    let mut truncated = string_entry("general.architecture", "mmproj");
    truncated.truncate(truncated.len() - 2);
    assert_eq!(
        inspect_architecture(&mut Cursor::new(synthetic_gguf(&[truncated]))),
        Err(MetadataError::Truncated)
    );
}
