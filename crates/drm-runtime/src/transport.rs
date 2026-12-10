//! Bounded line transport for trusted worker pipes.
use std::io::{self, BufRead, Write};

pub const MAX_FRAME: usize = 256 * 1024;

/// Reject oversized or unterminated frames without allocating beyond the limit.
/// After an error the caller must discard the channel.
pub fn read_frame(reader: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut frame = Vec::new();
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return if frame.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(io::ErrorKind::UnexpectedEof, "partial frame"))
            };
        }
        let end = chunk.iter().position(|&b| b == b'\n');
        let count = end.map_or(chunk.len(), |i| i + 1);
        if frame.len() + count > MAX_FRAME + 1 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
        }
        frame.extend_from_slice(&chunk[..count]);
        reader.consume(count);
        if end.is_some() {
            frame.pop();
            return Ok(Some(frame));
        }
    }
}

/// Single writer per channel. A failed write invalidates the channel.
pub fn write_frame(writer: &mut impl Write, frame: &[u8]) -> io::Result<()> {
    if frame.len() > MAX_FRAME || frame.contains(&b'\n') {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid frame"));
    }
    writer.write_all(frame)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn bounded_round_trip() {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, b"cancel").unwrap();
        write_frame(&mut bytes, &vec![b'x'; MAX_FRAME]).unwrap();
        let mut reader = Cursor::new(bytes);
        assert_eq!(read_frame(&mut reader).unwrap().unwrap(), b"cancel");
        assert_eq!(read_frame(&mut reader).unwrap().unwrap().len(), MAX_FRAME);
        assert!(read_frame(&mut reader).unwrap().is_none());
    }

    #[test]
    fn reject_invalid_frames() {
        assert!(read_frame(&mut Cursor::new(b"partial")).is_err());
        assert!(read_frame(&mut Cursor::new(vec![b'x'; MAX_FRAME + 2])).is_err());
        assert!(write_frame(&mut Vec::new(), b"a\nb").is_err());
        assert!(write_frame(&mut Vec::new(), &vec![0; MAX_FRAME + 1]).is_err());
    }
}
