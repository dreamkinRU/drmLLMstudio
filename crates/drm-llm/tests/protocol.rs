use drm_llm::protocol::*;
use std::io::{Cursor, Read};

fn encode(channel: Channel, frame: &Frame) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_frame(&mut bytes, channel, frame).unwrap();
    bytes
}

#[test]
fn handshake_roundtrip_and_build_mismatch() {
    let hello = Control::Hello {
        min_version: VERSION,
        max_version: VERSION,
    };
    let ack = Control::HelloAck {
        version: VERSION,
        build_id: "build-a".into(),
        capabilities: vec![Capability::Load],
    };
    let frame = Frame::Control(ack.clone());
    let bytes = encode(Channel::Control, &frame);
    assert_eq!(
        read_frame(&mut Cursor::new(bytes), Channel::Control),
        Ok(Some(frame))
    );
    assert_eq!(
        negotiate(&hello, &ack, "build-a"),
        Ok(vec![Capability::Load])
    );
    assert_eq!(
        negotiate(&hello, &ack, "build-b"),
        Err(ProtocolError::Negotiation)
    );
}

#[test]
fn text_roundtrip_preserves_unicode_and_exact_u64() {
    let frame = Frame::Text {
        generation_id: 7,
        sequence: u64::MAX,
        text: "Привет 🌍".into(),
    };
    let bytes = encode(Channel::Text, &frame);
    assert_eq!(
        read_frame(&mut Cursor::new(bytes), Channel::Text),
        Ok(Some(frame))
    );
}

#[test]
fn multiple_frames_and_clean_eof() {
    let frame = Frame::Control(Control::Shutdown);
    let bytes = encode(Channel::Control, &frame);
    let mut cursor = Cursor::new([bytes.clone(), bytes].concat());
    assert_eq!(
        read_frame(&mut cursor, Channel::Control),
        Ok(Some(frame.clone()))
    );
    assert_eq!(read_frame(&mut cursor, Channel::Control), Ok(Some(frame)));
    assert_eq!(read_frame(&mut cursor, Channel::Control), Ok(None));
}

#[test]
fn truncation_detected_at_every_boundary() {
    let bytes = encode(
        Channel::Control,
        &Frame::Control(Control::Cancel { generation_id: 3 }),
    );
    for n in 1..bytes.len() {
        assert_eq!(
            read_frame(&mut Cursor::new(&bytes[..n]), Channel::Control),
            Err(ProtocolError::Truncated)
        );
    }
}

#[test]
fn oversized_length_rejected_before_payload_read() {
    let mut bytes = encode(Channel::Control, &Frame::Control(Control::Shutdown));
    bytes[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut cursor = Cursor::new(bytes);
    assert_eq!(
        read_frame(&mut cursor, Channel::Control),
        Err(ProtocolError::InvalidLength)
    );
    assert_eq!(cursor.position(), HEADER_BYTES as u64);
}

#[test]
fn channels_cannot_be_interchanged() {
    let frame = Frame::Control(Control::Cancel { generation_id: 1 });
    let bytes = encode(Channel::Control, &frame);
    assert_eq!(
        read_frame(&mut Cursor::new(bytes), Channel::Text),
        Err(ProtocolError::WrongChannel)
    );
    let mut output = Vec::new();
    assert_eq!(
        write_frame(&mut output, Channel::Text, &frame),
        Err(ProtocolError::WrongChannel)
    );
    assert!(output.is_empty());
}

#[test]
fn invalid_version_and_reserved_bits() {
    let mut bytes = encode(Channel::Control, &Frame::Control(Control::Shutdown));
    bytes[4] = 1;
    assert_eq!(
        read_frame(&mut Cursor::new(&bytes), Channel::Control),
        Err(ProtocolError::UnsupportedVersion)
    );
    bytes[4] = VERSION as u8;
    bytes[7] = 1;
    assert_eq!(
        read_frame(&mut Cursor::new(bytes), Channel::Control),
        Err(ProtocolError::InvalidHeader)
    );
}

#[test]
fn invalid_utf8_is_not_replaced() {
    let mut bytes = encode(
        Channel::Text,
        &Frame::Text {
            generation_id: 1,
            sequence: 1,
            text: "x".into(),
        },
    );
    bytes[HEADER_BYTES] = 0xff;
    assert_eq!(
        read_frame(&mut Cursor::new(bytes), Channel::Text),
        Err(ProtocolError::InvalidUtf8)
    );
}

#[test]
fn zero_sequence_and_generation_rejected() {
    for (generation_id, sequence) in [(0, 1), (1, 0)] {
        let mut output = Vec::new();
        assert_eq!(
            write_frame(
                &mut output,
                Channel::Text,
                &Frame::Text {
                    generation_id,
                    sequence,
                    text: "x".into()
                }
            ),
            Err(ProtocolError::InvalidIdentity)
        );
        assert!(output.is_empty());
    }
}

#[test]
fn unknown_control_and_extra_fields_rejected() {
    for body in [
        r#"{"type":"exec"}"#,
        r#"{"type":"cancel","generation_id":1,"extra":true}"#,
    ] {
        let mut bytes = encode(Channel::Control, &Frame::Control(Control::Shutdown));
        bytes.truncate(HEADER_BYTES);
        bytes[24..28].copy_from_slice(&(body.len() as u32).to_le_bytes());
        bytes.extend_from_slice(body.as_bytes());
        assert_eq!(
            read_frame(&mut Cursor::new(bytes), Channel::Control),
            Err(ProtocolError::InvalidControl)
        );
    }
}

#[test]
fn control_rejects_unbounded_prompt_and_invalid_limits() {
    let frame = Frame::Control(Control::Generate {
        generation_id: 1,
        prompt: "x".repeat(128 * 1024 + 1),
        max_new_tokens: 1,
    });
    assert_eq!(
        write_frame(&mut Vec::new(), Channel::Control, &frame),
        Err(ProtocolError::InvalidControl)
    );
}

#[test]
fn partial_reads_are_supported() {
    struct ByteReader(Cursor<Vec<u8>>);
    impl Read for ByteReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let count = buf.len().min(1);
            self.0.read(&mut buf[..count])
        }
    }
    let frame = Frame::Control(Control::Hello {
        min_version: VERSION,
        max_version: VERSION,
    });
    let bytes = encode(Channel::Control, &frame);
    assert_eq!(
        read_frame(&mut ByteReader(Cursor::new(bytes)), Channel::Control),
        Ok(Some(frame))
    );
}

#[test]
fn terminal_requires_exact_text_watermark_and_v1_cannot_negotiate() {
    let terminal = Frame::Control(Control::Terminal {
        generation_id: 7,
        through_sequence: u64::MAX,
        state: TerminalState::Completed,
    });
    let encoded = encode(Channel::Control, &terminal);
    assert_eq!(
        read_frame(&mut Cursor::new(encoded), Channel::Control),
        Ok(Some(terminal))
    );
    let body = br#"{"type":"terminal","generation_id":7,"state":"completed"}"#;
    let mut missing = encode(Channel::Control, &Frame::Control(Control::Shutdown));
    missing.truncate(HEADER_BYTES);
    missing[24..28].copy_from_slice(&(body.len() as u32).to_le_bytes());
    missing.extend_from_slice(body);
    assert_eq!(
        read_frame(&mut Cursor::new(missing), Channel::Control),
        Err(ProtocolError::InvalidControl)
    );
    assert_eq!(
        negotiate(
            &Control::Hello {
                min_version: 1,
                max_version: 1,
            },
            &Control::HelloAck {
                version: VERSION,
                build_id: "build-a".into(),
                capabilities: vec![Capability::Generate],
            },
            "build-a",
        ),
        Err(ProtocolError::Negotiation)
    );
}
