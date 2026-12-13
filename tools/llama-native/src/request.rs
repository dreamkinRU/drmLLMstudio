//! Bounded request parser for the isolated native worker candidate.
use std::io::{self, Read};

pub const MAX_PROMPT: usize = 128 * 1024;

/// Wire format: little-endian u32 byte count followed by UTF-8 prompt.
pub fn read_prompt(mut input: impl Read) -> io::Result<String> {
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length == 0 || length > MAX_PROMPT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "prompt length"));
    }
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes)?;
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "prompt UTF-8"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_utf8() {
        assert_eq!(read_prompt(&b"\x03\0\0\0abc"[..]).unwrap(), "abc");
        for bad in [&b"\0\0\0\0"[..], &b"\xff\xff\xff\xff"[..],
                    &b"\x02\0\0\0a"[..], &b"\x01\0\0\0\xff"[..]] {
            assert!(read_prompt(bad).is_err());
        }
    }
}
