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
