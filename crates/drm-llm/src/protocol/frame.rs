use super::types::{io_error, valid_control, Channel, Control, Frame, ProtocolError};
use super::{HEADER_BYTES, MAX_CONTROL_BYTES, MAX_TEXT_BYTES, VERSION};
use std::io::{self, Read, Write};

const MAGIC: [u8; 4] = *b"DRMF";

fn validate_header(
    channel: Channel,
    kind: u8,
    generation: u64,
    sequence: u64,
    length: usize,
) -> Result<(), ProtocolError> {
    let (expected, max) = match kind {
        1 => (Channel::Control, MAX_CONTROL_BYTES),
        2 => (Channel::Text, MAX_TEXT_BYTES),
        _ => return Err(ProtocolError::InvalidHeader),
    };
    if channel != expected {
        return Err(ProtocolError::WrongChannel);
    }
    if length == 0 || length > max {
        return Err(ProtocolError::InvalidLength);
    }
    if (kind == 1 && (generation != 0 || sequence != 0))
        || (kind == 2 && (generation == 0 || sequence == 0))
    {
        return Err(ProtocolError::InvalidIdentity);
    }
    Ok(())
}

/// Clean EOF before a header is distinct from a truncated frame.
/// No allocation of payload occurs before validation of kind, channel and length.
pub fn read_frame(
    reader: &mut impl Read,
    channel: Channel,
) -> Result<Option<Frame>, ProtocolError> {
    let mut header = [0u8; HEADER_BYTES];
    match reader.read_exact(&mut header[..1]) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(io_error(error)),
    }
    reader.read_exact(&mut header[1..]).map_err(io_error)?;
    if header[..4] != MAGIC || header[7] != 0 {
        return Err(ProtocolError::InvalidHeader);
    }
    if u16::from_le_bytes([header[4], header[5]]) != VERSION {
        return Err(ProtocolError::UnsupportedVersion);
    }
    let kind = header[6];
    let generation = u64::from_le_bytes(
        header[8..16]
            .try_into()
            .map_err(|_| ProtocolError::InvalidHeader)?,
    );
    let sequence = u64::from_le_bytes(
        header[16..24]
            .try_into()
            .map_err(|_| ProtocolError::InvalidHeader)?,
    );
    let length = u32::from_le_bytes(
        header[24..28]
            .try_into()
            .map_err(|_| ProtocolError::InvalidHeader)?,
    ) as usize;
    validate_header(channel, kind, generation, sequence, length)?;
    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload).map_err(io_error)?;
    let frame = if kind == 1 {
        let control: Control =
            serde_json::from_slice(&payload).map_err(|_| ProtocolError::InvalidControl)?;
        if !valid_control(&control) {
            return Err(ProtocolError::InvalidControl);
        }
        Frame::Control(control)
    } else {
        Frame::Text {
            generation_id: generation,
            sequence,
            text: String::from_utf8(payload).map_err(|_| ProtocolError::InvalidUtf8)?,
        }
    };
    Ok(Some(frame))
}

/// Each channel has one writer. This codec does not schedule, authenticate or
/// authorize messages; transport must enforce independent bounded control queues.
pub fn write_frame(
    writer: &mut impl Write,
    channel: Channel,
    frame: &Frame,
) -> Result<(), ProtocolError> {
    let serialized;
    let (kind, generation, sequence, payload) = match frame {
        Frame::Control(control) => {
            if !valid_control(control) {
                return Err(ProtocolError::InvalidControl);
            }
            serialized = serde_json::to_vec(control).map_err(|_| ProtocolError::InvalidControl)?;
            (1, 0, 0, serialized.as_slice())
        }
        Frame::Text {
            generation_id,
            sequence,
            text,
        } => (2, *generation_id, *sequence, text.as_bytes()),
    };
    validate_header(channel, kind, generation, sequence, payload.len())?;
    let mut header = [0u8; HEADER_BYTES];
    header[..4].copy_from_slice(&MAGIC);
    header[4..6].copy_from_slice(&VERSION.to_le_bytes());
    header[6] = kind;
    header[8..16].copy_from_slice(&generation.to_le_bytes());
    header[16..24].copy_from_slice(&sequence.to_le_bytes());
    header[24..28].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    writer.write_all(&header).map_err(io_error)?;
    writer.write_all(payload).map_err(io_error)?;
    Ok(())
}

/// Decode exactly one already bounded transport packet using the canonical codec.
/// Reject trailing bytes so a packet cannot hide a second message.
pub fn decode_packet(channel: Channel, packet: &[u8]) -> Result<Frame, ProtocolError> {
    let mut reader = packet;
    let frame = read_frame(&mut reader, channel)?.ok_or(ProtocolError::Truncated)?;
    if !reader.is_empty() {
        return Err(ProtocolError::InvalidLength);
    }
    Ok(frame)
}
