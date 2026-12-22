use super::*;
use std::io::{self, Write};

#[cfg(test)]
mod closing_control_tests {
    use super::*;
    use std::time::{Duration, Instant};

    struct BrokenWriter;

    impl Write for BrokenWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn finish(mut closing: ClosingControl) -> Result<(), ProtocolError> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match closing.try_join() {
                Ok(result) => return result,
                Err(pending) => closing = pending,
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn closing_preserves_late_write_failure() {
        let outgoing = OutgoingControl::start(BrokenWriter);
        outgoing.enqueue(Control::Shutdown).unwrap();
        assert_eq!(finish(outgoing.close()), Err(ProtocolError::Io));
    }

    #[test]
    fn cancellation_revokes_negotiated_readiness() {
        let mut gate = GenerationGate::new("build".into(), "prompt".into(), 7).unwrap();
        let ack = Control::HelloAck {
            version: VERSION,
            build_id: "build".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        };
        gate.accept_ack(&ack).unwrap();
        assert!(gate.is_negotiated());
        gate.cancel();
        assert!(!gate.is_negotiated());
        assert_eq!(gate.generate("prompt", 8), Err(ProtocolError::Negotiation));
    }

    #[test]
    fn cancel_blocks_later_generation_enqueue() {
        let outgoing = OutgoingControl::start(io::sink());
        outgoing.request_cancel(7).unwrap();
        assert!(matches!(
            outgoing.enqueue(Control::Generate {
                generation_id: 7,
                prompt: "hello".into(),
                max_new_tokens: 8,
            }),
            Err(std::sync::mpsc::TrySendError::Disconnected(_))
        ));
        assert_eq!(
            outgoing.request_cancel(8),
            Err(ProtocolError::InvalidIdentity)
        );
        assert_eq!(finish(outgoing.close()), Ok(()));
    }

    #[test]
    fn cancel_cannot_overtake_generate() {
        #[derive(Clone, Default)]
        struct Capture(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Capture {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let capture = Capture::default();
        let outgoing = OutgoingControl::start(capture.clone());
        let generate = Control::Generate {
            generation_id: 1,
            prompt: "test".into(),
            max_new_tokens: 1,
        };
        outgoing.enqueue(generate.clone()).unwrap();
        assert_eq!(
            outgoing.results.recv_timeout(Duration::from_secs(2)),
            Ok(Ok(()))
        );
        assert_eq!(
            outgoing.request_cancel(2),
            Err(ProtocolError::InvalidIdentity)
        );
        outgoing.request_cancel(1).unwrap();
        assert_eq!(
            outgoing.results.recv_timeout(Duration::from_secs(2)),
            Ok(Ok(()))
        );
        outgoing
            .enqueue(Control::Cancel { generation_id: 1 })
            .unwrap();
        assert_eq!(finish(outgoing.close()), Ok(()));
        let bytes = capture.0.lock().unwrap();
        let mut reader = bytes.as_slice();
        assert_eq!(
            read_frame(&mut reader, Channel::Control),
            Ok(Some(Frame::Control(generate)))
        );
        assert_eq!(
            read_frame(&mut reader, Channel::Control),
            Ok(Some(Frame::Control(Control::Cancel { generation_id: 1 })))
        );
        assert_eq!(read_frame(&mut reader, Channel::Control), Ok(None));
    }

    #[test]
    fn cancellation_survives_immediate_close() {
        let output = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Sink {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(data);
                Ok(data.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let outgoing = OutgoingControl::start(Sink(output.clone()));
        let generate = Control::Generate {
            generation_id: 7,
            prompt: "ready".into(),
            max_new_tokens: 1,
        };
        outgoing.enqueue(generate.clone()).unwrap();
        assert_eq!(
            outgoing.results.recv_timeout(Duration::from_secs(2)),
            Ok(Ok(()))
        );
        outgoing.request_cancel(7).unwrap();
        assert_eq!(finish(outgoing.close()), Ok(()));
        let bytes = output.lock().unwrap();
        let mut reader = bytes.as_slice();
        assert_eq!(
            read_frame(&mut reader, Channel::Control),
            Ok(Some(Frame::Control(generate)))
        );
        assert_eq!(
            read_frame(&mut reader, Channel::Control),
            Ok(Some(Frame::Control(Control::Cancel { generation_id: 7 })))
        );
        assert_eq!(read_frame(&mut reader, Channel::Control), Ok(None));
    }

    // Stop exactly at the first flush, without relying on scheduling or sleeps.
    struct PausedFlush {
        bytes: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
        entered: Option<std::sync::mpsc::Sender<()>>,
        release: std::sync::mpsc::Receiver<bool>,
    }
    impl Write for PausedFlush {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.bytes.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            if let Some(entered) = self.entered.take() {
                entered.send(()).unwrap();
                if !self.release.recv_timeout(Duration::from_secs(3)).unwrap() {
                    return Err(io::Error::other("flush failed"));
                }
            }
            Ok(())
        }
    }

    #[test]
    fn revocation_in_a_full_queue_sends_neither_generate_nor_orphan_cancel() {
        let bytes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (entered, wait) = std::sync::mpsc::channel();
        let (release, resume) = std::sync::mpsc::channel();
        let outgoing = OutgoingControl::start(PausedFlush {
            bytes: bytes.clone(),
            entered: Some(entered),
            release: resume,
        });
        let hello = GenerationGate::new("build".into(), "ready".into(), 7)
            .unwrap()
            .hello();
        outgoing.enqueue(hello.clone()).unwrap();
        wait.recv_timeout(Duration::from_secs(2)).unwrap();
        outgoing
            .enqueue(Control::Generate {
                generation_id: 7,
                prompt: "ready".into(),
                max_new_tokens: 1,
            })
            .unwrap();
        for _ in 0..7 {
            outgoing.enqueue(hello.clone()).unwrap();
        }
        assert!(matches!(
            outgoing.enqueue(hello.clone()),
            Err(std::sync::mpsc::TrySendError::Full(_))
        ));
        outgoing.request_cancel(7).unwrap();
        release.send(true).unwrap();
        assert_eq!(finish(outgoing.close()), Ok(()));
        let output = bytes.lock().unwrap();
        let mut reader = output.as_slice();
        for _ in 0..8 {
            assert_eq!(
                read_frame(&mut reader, Channel::Control),
                Ok(Some(Frame::Control(hello.clone())))
            );
        }
        assert_eq!(read_frame(&mut reader, Channel::Control), Ok(None));
    }

    #[test]
    fn cancel_during_flush_follows_only_a_successful_generate() {
        for success in [true, false] {
            let bytes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let (entered, wait) = std::sync::mpsc::channel();
            let (release, resume) = std::sync::mpsc::channel();
            let outgoing = OutgoingControl::start(PausedFlush {
                bytes: bytes.clone(),
                entered: Some(entered),
                release: resume,
            });
            let generate = Control::Generate {
                generation_id: 7,
                prompt: "ready".into(),
                max_new_tokens: 1,
            };
            outgoing.enqueue(generate.clone()).unwrap();
            wait.recv_timeout(Duration::from_secs(2)).unwrap();
            outgoing.request_cancel(7).unwrap();
            release.send(success).unwrap();
            assert_eq!(
                finish(outgoing.close()),
                if success {
                    Ok(())
                } else {
                    Err(ProtocolError::Io)
                }
            );
            let output = bytes.lock().unwrap();
            let mut reader = output.as_slice();
            assert_eq!(
                read_frame(&mut reader, Channel::Control),
                Ok(Some(Frame::Control(generate.clone())))
            );
            if success {
                assert_eq!(
                    read_frame(&mut reader, Channel::Control),
                    Ok(Some(Frame::Control(Control::Cancel { generation_id: 7 })))
                );
            }
            assert_eq!(read_frame(&mut reader, Channel::Control), Ok(None));
        }
    }

    #[test]
    fn control_writer_roundtrip_hello_generate() {
        let output = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Sink {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(data);
                Ok(data.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let outgoing = OutgoingControl::start(Sink(output.clone()));
        outgoing
            .enqueue(Control::Hello {
                min_version: VERSION,
                max_version: VERSION,
            })
            .unwrap();
        outgoing
            .enqueue(Control::Generate {
                generation_id: 7,
                prompt: "hello".into(),
                max_new_tokens: 8,
            })
            .unwrap();
        assert_eq!(finish(outgoing.close()), Ok(()));
        let bytes = output.lock().unwrap();
        let mut reader = bytes.as_slice();
        assert_eq!(
            read_frame(&mut reader, Channel::Control),
            Ok(Some(Frame::Control(Control::Hello {
                min_version: VERSION,
                max_version: VERSION,
            })))
        );
        assert_eq!(
            read_frame(&mut reader, Channel::Control),
            Ok(Some(Frame::Control(Control::Generate {
                generation_id: 7,
                prompt: "hello".into(),
                max_new_tokens: 8,
            })))
        );
        assert_eq!(read_frame(&mut reader, Channel::Control), Ok(None));
    }

    #[test]
    fn rejects_truncated_control_payload_without_resync() {
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            Channel::Control,
            &Frame::Control(Control::Cancel { generation_id: 7 }),
        )
        .unwrap();
        bytes.pop();
        assert_eq!(
            read_frame(&mut bytes.as_slice(), Channel::Control),
            Err(ProtocolError::Truncated)
        );
    }

    #[test]
    fn rejects_wrong_stream_before_payload_allocation() {
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            Channel::Text,
            &Frame::Text {
                generation_id: 7,
                sequence: 1,
                text: "hello".into(),
            },
        )
        .unwrap();
        assert_eq!(
            read_frame(&mut bytes.as_slice(), Channel::Control),
            Err(ProtocolError::WrongChannel)
        );
    }

    #[test]
    fn closing_drains_successful_write() {
        let outgoing = OutgoingControl::start(io::sink());
        outgoing.enqueue(Control::Shutdown).unwrap();
        assert_eq!(finish(outgoing.close()), Ok(()));
    }
}

#[cfg(test)]
mod packet_tests {
    use super::*;

    #[test]
    fn packet_preserves_multiline_text_and_rejects_trailing_data() {
        let frame = Frame::Text {
            generation_id: 1,
            sequence: 1,
            text: "hello\nworld".into(),
        };
        let mut packet = Vec::new();
        write_frame(&mut packet, Channel::Text, &frame).unwrap();
        assert_eq!(decode_packet(Channel::Text, &packet), Ok(frame));
        assert_eq!(
            decode_packet(Channel::Control, &packet),
            Err(ProtocolError::WrongChannel)
        );
        packet.push(0);
        assert_eq!(
            decode_packet(Channel::Text, &packet),
            Err(ProtocolError::InvalidLength)
        );
    }
}

#[cfg(test)]
mod gate_cancel_tests {
    use super::*;
    #[test]
    fn cancellation_revokes_dispatch() {
        let mut gate = GenerationGate::new("build".into(), "prompt".into(), 1).unwrap();
        gate.accept_ack(&Control::HelloAck {
            version: VERSION,
            build_id: "build".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        })
        .unwrap();
        gate.cancel();
        assert_eq!(gate.generate("prompt", 8), Err(ProtocolError::Negotiation));
    }
}

#[cfg(test)]
mod generation_gate_tests {
    use super::*;

    #[test]
    fn cancellation_revokes_dispatch_before_and_after_ack() {
        let ack = Control::HelloAck {
            version: VERSION,
            build_id: "build".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        };
        let mut before = GenerationGate::new("build".into(), "prompt".into(), 7).unwrap();
        before.cancel();
        assert_eq!(before.accept_ack(&ack), Err(ProtocolError::Negotiation));
        assert_eq!(
            before.generate("prompt", 4),
            Err(ProtocolError::Negotiation)
        );
        assert!(!before.is_dispatched());

        let mut after = GenerationGate::new("build".into(), "prompt".into(), 7).unwrap();
        after.accept_ack(&ack).unwrap();
        after.cancel();
        assert_eq!(after.generate("prompt", 4), Err(ProtocolError::Negotiation));
        assert!(!after.is_dispatched());
    }

    #[test]
    fn generation_requires_expected_build_capabilities_and_admitted_prompt() {
        let mut gate = GenerationGate::new("build".into(), "accepted".into(), 7).unwrap();
        assert_eq!(
            gate.generate("accepted", 8),
            Err(ProtocolError::Negotiation)
        );
        let ack = |build: &str, capabilities| Control::HelloAck {
            version: VERSION,
            build_id: build.into(),
            capabilities,
        };
        let required = vec![Capability::Generate, Capability::Cancel];
        assert_eq!(
            gate.accept_ack(&ack("wrong", required.clone())),
            Err(ProtocolError::Negotiation)
        );
        assert_eq!(
            gate.accept_ack(&ack("build", vec![Capability::Generate])),
            Err(ProtocolError::Negotiation)
        );
        gate.accept_ack(&ack("build", required.clone())).unwrap();
        assert_eq!(
            gate.accept_ack(&ack("build", required)),
            Err(ProtocolError::Negotiation)
        );
        assert_eq!(
            gate.generate("substituted", 8),
            Err(ProtocolError::InvalidControl)
        );
        assert_eq!(
            gate.generate("accepted", 8),
            Ok(Control::Generate {
                generation_id: 7,
                prompt: "accepted".into(),
                max_new_tokens: 8,
            })
        );
        assert_eq!(
            gate.generate("accepted", 8),
            Err(ProtocolError::Negotiation)
        );
    }
}
