use drm_llm::protocol::{
    decode_packet, write_frame, Capability, Channel, Control, Frame, TerminalState, HEADER_BYTES,
    MAX_CONTROL_BYTES, MAX_TEXT_BYTES, VERSION,
};

struct Recorded {
    name: &'static str,
    channel: Channel,
    frame: Frame,
    bytes: &'static [u8],
}

fn recorded_history() -> Vec<Recorded> {
    vec![
        Recorded {
            name: "hello",
            channel: Channel::Control,
            frame: Frame::Control(Control::Hello {
                min_version: VERSION,
                max_version: VERSION,
            }),
            bytes: include_bytes!("fixtures/drmf-history/hello.bin"),
        },
        Recorded {
            name: "hello_ack",
            channel: Channel::Control,
            frame: Frame::Control(Control::HelloAck {
                version: VERSION,
                build_id: "recorded-build".into(),
                capabilities: vec![Capability::Load, Capability::Generate, Capability::Cancel],
            }),
            bytes: include_bytes!("fixtures/drmf-history/hello_ack.bin"),
        },
        Recorded {
            name: "generate",
            channel: Channel::Control,
            frame: Frame::Control(Control::Generate {
                generation_id: 42,
                prompt: "Recorded prompt 🌍".into(),
                max_new_tokens: 64,
            }),
            bytes: include_bytes!("fixtures/drmf-history/generate.bin"),
        },
        Recorded {
            name: "text_1",
            channel: Channel::Text,
            frame: Frame::Text {
                generation_id: 42,
                sequence: 1,
                text: "Первый chunk 🌍".into(),
            },
            bytes: include_bytes!("fixtures/drmf-history/text_1.bin"),
        },
        Recorded {
            name: "text_2",
            channel: Channel::Text,
            frame: Frame::Text {
                generation_id: 42,
                sequence: 2,
                text: "Second chunk".into(),
            },
            bytes: include_bytes!("fixtures/drmf-history/text_2.bin"),
        },
        Recorded {
            name: "cancel",
            channel: Channel::Control,
            frame: Frame::Control(Control::Cancel { generation_id: 42 }),
            bytes: include_bytes!("fixtures/drmf-history/cancel.bin"),
        },
        Recorded {
            name: "terminal",
            channel: Channel::Control,
            frame: Frame::Control(Control::Terminal {
                generation_id: 42,
                through_sequence: 2,
                state: TerminalState::Cancelled,
            }),
            bytes: include_bytes!("fixtures/drmf-history/terminal.bin"),
        },
        Recorded {
            name: "shutdown",
            channel: Channel::Control,
            frame: Frame::Control(Control::Shutdown),
            bytes: include_bytes!("fixtures/drmf-history/shutdown.bin"),
        },
    ]
}

#[test]
fn recorded_history_matches_canonical_frames_exactly() {
    for recorded in recorded_history() {
        let mut encoded = Vec::new();
        write_frame(&mut encoded, recorded.channel, &recorded.frame).unwrap();
        assert_eq!(encoded, recorded.bytes, "{}", recorded.name);
        assert_eq!(
            decode_packet(recorded.channel, recorded.bytes),
            Ok(recorded.frame),
            "{}",
            recorded.name
        );
    }
}

struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

fn mutate(recorded: &Recorded, other: &[u8], rng: &mut XorShift) -> Vec<u8> {
    let mut bytes = recorded.bytes.to_vec();
    match rng.below(6) {
        0 => {
            let position = rng.below(bytes.len());
            bytes[position] ^= 1 << rng.below(8);
        }
        1 => {
            let cut = rng.below(bytes.len() + 1);
            bytes.truncate(cut);
        }
        2 => {
            let extra = 1 + rng.below(8);
            for _ in 0..extra {
                bytes.push(rng.next() as u8);
            }
        }
        3 => {
            let maximum = match recorded.channel {
                Channel::Control => MAX_CONTROL_BYTES,
                Channel::Text => MAX_TEXT_BYTES,
            };
            let length = match rng.below(5) {
                0 => 0,
                1 => 1,
                2 => u32::MAX as usize,
                3 => maximum + 1,
                _ => HEADER_BYTES,
            };
            bytes[24..28].copy_from_slice(&(length as u32).to_le_bytes());
        }
        4 => {
            let payload = &other[HEADER_BYTES..];
            bytes.truncate(HEADER_BYTES);
            bytes[24..28].copy_from_slice(&(payload.len() as u32).to_le_bytes());
            bytes.extend_from_slice(payload);
        }
        _ => bytes.extend_from_slice(recorded.bytes),
    }
    bytes
}

#[test]
fn recorded_history_fuzz_style_mutations_never_panic_and_roundtrip() {
    const SEED: u64 = 0xD12F_59A3_77B1_204D;
    const ITERATIONS: usize = 2_000;
    let records = recorded_history();
    let mut rng = XorShift(SEED);
    for recorded in &records {
        for iteration in 0..ITERATIONS {
            let other = records[rng.below(records.len())].bytes;
            let mutated = mutate(recorded, other, &mut rng);
            let decoded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                decode_packet(recorded.channel, &mutated)
            }))
            .unwrap_or_else(|_| {
                panic!(
                    "DRMF fuzz panic: frame={} iteration={iteration} seed={SEED:#x}",
                    recorded.name
                )
            });
            if let Ok(frame) = decoded {
                let mut encoded = Vec::new();
                write_frame(&mut encoded, recorded.channel, &frame).unwrap();
                assert_eq!(
                    decode_packet(recorded.channel, &encoded),
                    Ok(frame),
                    "frame={} iteration={iteration} seed={SEED:#x}",
                    recorded.name
                );
            }
        }
    }
    eprintln!(
        "DRMF_FUZZ_PASS frames={} iterations={} seed={SEED:#x}",
        records.len(),
        records.len() * ITERATIONS
    );
}
