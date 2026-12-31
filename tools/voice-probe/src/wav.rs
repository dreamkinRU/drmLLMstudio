// Strict input boundary for the first probe: PCM16 mono, 16 kHz, RIFF/WAVE.
use std::io::{self, Read};
use std::path::Path;

pub const MAX_BYTES: usize = 32 * 1024 * 1024;

pub fn read(path: &Path) -> Result<Vec<f32>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e: io::Error| e.to_string())?;
    decode(&bytes)
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

pub fn decode(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if bytes.len() > MAX_BYTES {
        return Err("WAV exceeds 32 MiB probe limit".into());
    }
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("expected RIFF/WAVE".into());
    }
    let end = (u32_at(bytes, 4) as usize)
        .checked_add(8)
        .ok_or("RIFF size overflow")?;
    if end != bytes.len() || end < 12 {
        return Err("RIFF size mismatch".into());
    }
    let mut pos = 12;
    let mut fmt_seen = false;
    let mut data = None;
    while pos < end {
        if end - pos < 8 {
            return Err("truncated chunk header".into());
        }
        let tag = &bytes[pos..pos + 4];
        let size = u32_at(bytes, pos + 4) as usize;
        let start = pos + 8;
        let stop = start.checked_add(size).ok_or("chunk size overflow")?;
        let next = stop.checked_add(size % 2).ok_or("padding overflow")?;
        if next > end {
            return Err("truncated chunk".into());
        }
        let payload = &bytes[start..stop];
        if tag == b"fmt " {
            if fmt_seen || size < 16 {
                return Err("invalid or duplicate fmt chunk".into());
            }
            if u16_at(payload, 0) != 1
                || u16_at(payload, 2) != 1
                || u32_at(payload, 4) != 16_000
                || u32_at(payload, 8) != 32_000
                || u16_at(payload, 12) != 2
                || u16_at(payload, 14) != 16
            {
                return Err("expected PCM16 mono 16 kHz (convert before probing)".into());
            }
            fmt_seen = true;
        } else if tag == b"data" {
            if data.is_some() || size == 0 || size % 2 != 0 {
                return Err("invalid or duplicate data chunk".into());
            }
            data = Some(payload);
        }
        pos = next;
    }
    if !fmt_seen {
        return Err("missing fmt chunk".into());
    }
    let data = data.ok_or("missing data chunk")?;
    Ok(data
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut b = b"RIFF".to_vec();
        b.extend(40u32.to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(16_000u32.to_le_bytes());
        b.extend(32_000u32.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend(4u32.to_le_bytes());
        b.extend(i16::MIN.to_le_bytes());
        b.extend(0i16.to_le_bytes());
        b
    }

    #[test]
    fn pcm_scaling() {
        assert_eq!(decode(&fixture()).unwrap(), vec![-1.0, 0.0]);
    }

    #[test]
    fn rejects_truncated_and_wrong_rate() {
        let mut b = fixture();
        b.pop();
        assert!(decode(&b).is_err());
        let mut b = fixture();
        b[24..28].copy_from_slice(&48_000u32.to_le_bytes());
        assert!(decode(&b).is_err());
    }

    #[test]
    fn rejects_overflowing_chunk_and_wrong_encoding() {
        let mut b = fixture();
        b[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&b).is_err());
        let mut b = fixture();
        b[20..22].copy_from_slice(&3u16.to_le_bytes());
        assert!(decode(&b).is_err());
    }

    #[test]
    fn accepts_padded_metadata_chunk() {
        let mut b = fixture();
        b.splice(36..36, [b'J', b'U', b'N', b'K', 1, 0, 0, 0, 42, 0]);
        let len = (b.len() - 8) as u32;
        b[4..8].copy_from_slice(&len.to_le_bytes());
        assert_eq!(decode(&b).unwrap(), vec![-1.0, 0.0]);
    }
}
