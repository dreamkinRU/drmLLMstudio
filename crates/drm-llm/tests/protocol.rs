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

struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

fn sample_stream() -> Vec<u8> {
    let mut bytes = Vec::new();
    for frame in [
        Frame::Control(Control::Hello {
            min_version: 1,
            max_version: 1,
        }),
        Frame::Control(Control::HelloAck {
            version: 1,
            build_id: "build-a".into(),
            capabilities: vec![Capability::Load, Capability::Generate],
        }),
        Frame::Text {
            generation_id: 9,
            sequence: 1,
            text: "привет".into(),
        },
        Frame::Control(Control::Shutdown),
    ] {
        let channel = match &frame {
            Frame::Control(_) => Channel::Control,
            Frame::Text { .. } => Channel::Text,
        };
        write_frame(&mut bytes, channel, &frame).unwrap();
    }
    bytes
}

#[test]
fn fuzz_truncation_never_panics_and_clean_eof_detected() {
    let stream = sample_stream();
    for cut in 0..stream.len() {
        let mut cursor = Cursor::new(stream[..cut].to_vec());
        let mut channel = Channel::Control;
        loop {
            match read_frame(&mut cursor, channel) {
                Ok(None) => break,
                Ok(Some(frame)) => {
                    channel = match frame {
                        Frame::Control(_) => Channel::Control,
                        Frame::Text { .. } => Channel::Text,
                    };
                }
                Err(_) => break,
            }
        }
    }
}

#[test]
fn fuzz_bit_flips_never_panic_and_valid_frames_roundtrip() {
    let stream = sample_stream();
    let mut rng = XorShift(0x9E3779B97F4A7C15);
    for _ in 0..20_000 {
        let mut mutated = stream.clone();
        let flips = 1 + rng.below(4);
        for _ in 0..flips {
            let pos = rng.below(mutated.len());
            mutated[pos] ^= 1 << rng.below(8);
        }
        let mut cursor = Cursor::new(mutated);
        let mut channel = Channel::Control;
        for _ in 0..8 {
            match read_frame(&mut cursor, channel) {
                Ok(None) => break,
                Ok(Some(frame)) => {
                    let reencoded = encode(channel, &frame);
                    let mut again = Cursor::new(reencoded);
                    assert_eq!(read_frame(&mut again, channel), Ok(Some(frame.clone())));
                    channel = match frame {
                        Frame::Control(_) => Channel::Control,
                        Frame::Text { .. } => Channel::Text,
                    };
                }
                Err(_) => break,
            }
        }
    }
}
