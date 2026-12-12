//! LLM-01: bounded framed codec, independent control/data streams.
//! Invalid frames are fatal to the connection; no scan-for-magic resynchronization.
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

// v2 makes the final text watermark mandatory on the independent control stream.
pub const VERSION: u16 = 2;
pub const HEADER_BYTES: usize = 28;
pub const MAX_CONTROL_BYTES: usize = 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 64 * 1024;
const MAGIC: [u8; 4] = *b"DRMF";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Channel {
    Control,
    Text,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Tokenize,
    Load,
    Generate,
    Cancel,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Hello {
        min_version: u16,
        max_version: u16,
    },
    HelloAck {
        version: u16,
        build_id: String,
        capabilities: Vec<Capability>,
    },
    Load {
        request_id: u64,
        artifact_id: String,
    },
    Unload {
        request_id: u64,
    },
    Generate {
        generation_id: u64,
        prompt: String,
        max_new_tokens: u32,
    },
    Cancel {
        generation_id: u64,
    },
    Ack {
        request_id: u64,
    },
    Terminal {
        generation_id: u64,
        through_sequence: u64,
        state: TerminalState,
    },
    Error {
        request_id: u64,
        code: String,
        message: String,
    },
    Shutdown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalState {
    Completed,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Frame {
    Control(Control),
    Text {
        generation_id: u64,
        sequence: u64,
        text: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    Io,
    Truncated,
    InvalidHeader,
    UnsupportedVersion,
    WrongChannel,
    InvalidLength,
    InvalidControl,
    InvalidUtf8,
    InvalidIdentity,
    Negotiation,
}

fn io_error(error: io::Error) -> ProtocolError {
    if error.kind() == io::ErrorKind::UnexpectedEof {
        ProtocolError::Truncated
    } else {
        ProtocolError::Io
    }
}

fn id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
}

fn valid_control(control: &Control) -> bool {
    match control {
        Control::Hello {
            min_version,
            max_version,
        } => *min_version > 0 && min_version <= max_version,
        Control::HelloAck {
            version,
            build_id,
            capabilities,
        } => {
            *version > 0
                && id(build_id)
                && capabilities.len() <= 4
                && capabilities
                    .iter()
                    .enumerate()
                    .all(|(i, value)| !capabilities[..i].contains(value))
        }
        Control::Load {
            request_id,
            artifact_id,
        } => *request_id != 0 && id(artifact_id),
        Control::Unload { request_id } | Control::Ack { request_id } => *request_id != 0,
        Control::Generate {
            generation_id,
            prompt,
            max_new_tokens,
        } => {
            *generation_id != 0
                && !prompt.is_empty()
                && prompt.len() <= 128 * 1024
                && (1..=32768).contains(max_new_tokens)
        }
        Control::Cancel { generation_id } | Control::Terminal { generation_id, .. } => {
            *generation_id != 0
        }
        Control::Error {
            request_id,
            code,
            message,
        } => *request_id != 0 && id(code) && message.len() <= 4096,
        Control::Shutdown => true,
    }
}

/// Check declared build/version against trusted launch expectations. This is
/// protocol compatibility only; a worker's self-report is not binary trust.
pub fn negotiate(
    hello: &Control,
    ack: &Control,
    expected_build: &str,
) -> Result<Vec<Capability>, ProtocolError> {
    match (hello, ack) {
        (
            Control::Hello {
                min_version,
                max_version,
            },
            Control::HelloAck {
                version,
                build_id,
                capabilities,
            },
        ) if valid_control(hello)
            && valid_control(ack)
            && id(expected_build)
            && *version == VERSION
            && min_version <= version
            && version <= max_version
            && build_id == expected_build =>
        {
            Ok(capabilities.clone())
        }
        _ => Err(ProtocolError::Negotiation),
    }
}

/// One admitted generation, with a single successful negotiation and dispatch.
pub struct GenerationGate {
    expected_build: String,
    prompt: String,
    generation_id: u64,
    negotiated: bool,
    dispatched: bool,
}

impl GenerationGate {
    pub fn new(
        expected_build: String,
        prompt: String,
        generation_id: u64,
    ) -> Result<Self, ProtocolError> {
        if !id(&expected_build)
            || generation_id == 0
            || prompt.is_empty()
            || prompt.len() > 128 * 1024
        {
            return Err(ProtocolError::InvalidControl);
        }
        Ok(Self {
            expected_build,
            prompt,
            generation_id,
            negotiated: false,
            dispatched: false,
        })
    }

    pub fn hello(&self) -> Control {
        Control::Hello {
            min_version: VERSION,
            max_version: VERSION,
        }
    }

    pub fn accept_ack(&mut self, ack: &Control) -> Result<(), ProtocolError> {
        if self.negotiated {
            return Err(ProtocolError::Negotiation);
        }
        let capabilities = negotiate(&self.hello(), ack, &self.expected_build)?;
        if !capabilities.contains(&Capability::Generate)
            || !capabilities.contains(&Capability::Cancel)
        {
            return Err(ProtocolError::Negotiation);
        }
        self.negotiated = true;
        Ok(())
    }

    /// Consume the dispatch permit before returning the command. A failed
    /// enqueue requires aborting the generation, not replaying it.
    pub fn generate(
        &mut self,
        prompt: &str,
        max_new_tokens: u32,
    ) -> Result<Control, ProtocolError> {
        if !self.negotiated || self.dispatched {
            return Err(ProtocolError::Negotiation);
        }
        if prompt != self.prompt || !(1..=4096).contains(&max_new_tokens) {
            return Err(ProtocolError::InvalidControl);
        }
        self.dispatched = true;
        Ok(Control::Generate {
            generation_id: self.generation_id,
            prompt: self.prompt.clone(),
            max_new_tokens,
        })
    }
}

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

/// Read independent control and text channels on dedicated threads.
/// Bounded queues preserve backpressure without blocking the host poll loop.
pub struct IncomingChannels {
    pub control: std::sync::mpsc::Receiver<Result<Option<Frame>, ProtocolError>>,
    pub text: std::sync::mpsc::Receiver<Result<Option<Frame>, ProtocolError>>,
    readers: [std::thread::JoinHandle<()>; 2],
}

impl IncomingChannels {
    pub fn start<C: Read + Send + 'static, T: Read + Send + 'static>(control: C, text: T) -> Self {
        fn spawn<R: Read + Send + 'static>(
            mut reader: R,
            channel: Channel,
        ) -> (
            std::sync::mpsc::Receiver<Result<Option<Frame>, ProtocolError>>,
            std::thread::JoinHandle<()>,
        ) {
            let (tx, rx) = std::sync::mpsc::sync_channel(8);
            let thread = std::thread::spawn(move || loop {
                let frame = read_frame(&mut reader, channel);
                let done = !matches!(&frame, Ok(Some(_)));
                if tx.send(frame).is_err() || done {
                    break;
                }
            });
            (rx, thread)
        }
        let (control, c) = spawn(control, Channel::Control);
        let (text, t) = spawn(text, Channel::Text);
        Self {
            control,
            text,
            readers: [c, t],
        }
    }

    /// The owner must close the process scope and retain unfinished handles.
    pub fn close(self) -> [std::thread::JoinHandle<()>; 2] {
        self.readers
    }
}

/// Single writer for the independent control stream. The host retains the
/// thread handle until the owned process has closed the stream.
// A pending cancel remains reserved until its Generate has been flushed.
fn take_ready_cancel(pending: &std::sync::atomic::AtomicU64, generated: u64) -> u64 {
    use std::sync::atomic::Ordering;
    if generated == 0 {
        return 0;
    }
    pending
        .compare_exchange(generated, 0, Ordering::AcqRel, Ordering::Acquire)
        .map_or(0, |id| id)
}

pub struct OutgoingControl {
    sender: std::sync::mpsc::SyncSender<Control>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub results: std::sync::mpsc::Receiver<Result<(), ProtocolError>>,
    writer: std::thread::JoinHandle<()>,
}

impl OutgoingControl {
    pub fn start<W: Write + Send + 'static>(mut writer: W) -> Self {
        let (sender, queue) = std::sync::mpsc::sync_channel(8);
        let (tx, results) = std::sync::mpsc::sync_channel(8);
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let pending = cancel.clone();
        let writer = std::thread::spawn(move || {
            let mut generated = 0;
            loop {
                let id = take_ready_cancel(&pending, generated);
                let control = if id != 0 {
                    Control::Cancel { generation_id: id }
                } else {
                    match queue.recv_timeout(std::time::Duration::from_millis(10)) {
                        Ok(control) => control,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                };
                let next_generation = match &control {
                    Control::Generate { generation_id, .. } => Some(*generation_id),
                    _ => None,
                };
                let result = write_frame(&mut writer, Channel::Control, &Frame::Control(control))
                    .and_then(|_| writer.flush().map_err(io_error));
                let failed = result.is_err();
                if !failed {
                    if let Some(id) = next_generation {
                        generated = id;
                    }
                }
                if tx.send(result).is_err() || failed {
                    break;
                }
            }
        });
        Self {
            sender,
            cancel,
            results,
            writer,
        }
    }

    pub fn enqueue(&self, control: Control) -> Result<(), std::sync::mpsc::TrySendError<Control>> {
        self.sender.try_send(control)
    }

    /// One active generation per worker; never overwrite another pending cancel.
    pub fn request_cancel(&self, generation_id: u64) -> Result<(), ProtocolError> {
        use std::sync::atomic::Ordering;
        if generation_id == 0 {
            return Err(ProtocolError::InvalidIdentity);
        }
        match self
            .cancel
            .compare_exchange(0, generation_id, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => Ok(()),
            Err(id) if id == generation_id => Ok(()),
            Err(_) => Err(ProtocolError::InvalidIdentity),
        }
    }

    pub fn close(self) -> std::thread::JoinHandle<()> {
        self.writer
    }
}

#[cfg(test)]
mod packet_tests {
    use super::*;

    #[test]
    fn writer_flushes_generate_before_early_cancel() {
        #[derive(Clone, Default)]
        struct Capture(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for Capture {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let capture = Capture::default();
        let outgoing = OutgoingControl::start(capture.clone());
        let generate = Control::Generate {
            generation_id: 7,
            prompt: "test".into(),
            max_new_tokens: 8,
        };
        outgoing.request_cancel(7).unwrap();
        outgoing.enqueue(generate.clone()).unwrap();
        for _ in 0..2 {
            outgoing
                .results
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap()
                .unwrap();
        }
        outgoing.close().join().unwrap();
        let mut expected = Vec::new();
        write_frame(&mut expected, Channel::Control, &Frame::Control(generate)).unwrap();
        write_frame(
            &mut expected,
            Channel::Control,
            &Frame::Control(Control::Cancel { generation_id: 7 }),
        )
        .unwrap();
        assert_eq!(*capture.0.lock().unwrap(), expected);
    }

    #[test]
    fn cancel_waits_for_matching_generate() {
        use std::sync::atomic::{AtomicU64, Ordering};
        let pending = AtomicU64::new(7);
        assert_eq!(take_ready_cancel(&pending, 0), 0);
        assert_eq!(take_ready_cancel(&pending, 6), 0);
        assert_eq!(pending.load(Ordering::Acquire), 7);
        assert_eq!(take_ready_cancel(&pending, 7), 7);
        assert_eq!(take_ready_cancel(&pending, 7), 0);
    }

    #[test]
    fn packet_rejects_every_truncated_prefix() {
        let frame = Frame::Control(Control::Cancel { generation_id: 7 });
        let mut packet = Vec::new();
        write_frame(&mut packet, Channel::Control, &frame).unwrap();
        for end in 0..packet.len() {
            assert_eq!(
                decode_packet(Channel::Control, &packet[..end]),
                Err(ProtocolError::Truncated)
            );
        }
        assert_eq!(decode_packet(Channel::Control, &packet), Ok(frame));
    }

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
mod generation_gate_tests {
    use super::*;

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
