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
    cancelled: bool,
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
            cancelled: false,
        })
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    pub fn is_negotiated(&self) -> bool {
        self.negotiated && !self.cancelled
    }

    pub fn is_dispatched(&self) -> bool {
        self.dispatched
    }

    pub fn hello(&self) -> Control {
        Control::Hello {
            min_version: VERSION,
            max_version: VERSION,
        }
    }

    pub fn accept_ack(&mut self, ack: &Control) -> Result<(), ProtocolError> {
        if self.negotiated || self.cancelled {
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
        if !self.negotiated || self.dispatched || self.cancelled {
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
    readers: Option<[std::thread::JoinHandle<()>; 2]>,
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
            readers: Some([c, t]),
        }
    }

    /// Reader handles can be moved to the owner without dropping the queued
    /// frames. Receivers must remain live until each reader is joined.
    pub fn take_readers(&mut self) -> Option<[std::thread::JoinHandle<()>; 2]> {
        self.readers.take()
    }

    /// The owner must close the process scope and retain unfinished handles.
    pub fn close(mut self) -> [std::thread::JoinHandle<()>; 2] {
        self.take_readers().expect("readers already taken")
    }
}

/// Single writer for the independent control stream. The host retains the
/// thread handle until the owned process has closed the stream.
pub struct OutgoingControl {
    sender: std::sync::mpsc::SyncSender<Control>,
    queued: std::cell::Cell<Option<u64>>,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub results: std::sync::mpsc::Receiver<Result<(), ProtocolError>>,
    writer: std::thread::JoinHandle<()>,
}

impl OutgoingControl {
    pub fn start<W: Write + Send + 'static>(mut writer: W) -> Self {
        let (sender, queue) = std::sync::mpsc::sync_channel(8);
        let (tx, results) = std::sync::mpsc::sync_channel(8);
        let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let intent = cancelled.clone();
        let writer = std::thread::spawn(move || {
            use std::sync::atomic::Ordering;
            use std::sync::mpsc::RecvTimeoutError;
            // Each owned transport accepts at most one Generate. Only this
            // writer can establish that the complete frame was flushed.
            let mut flushed = None;
            let mut disconnected = false;
            loop {
                let cancel_id = intent.load(Ordering::Acquire);
                let control = if flushed == Some(cancel_id) {
                    flushed = None; // A repeated request cannot send a second frame.
                    Control::Cancel {
                        generation_id: cancel_id,
                    }
                } else if disconnected {
                    break;
                } else {
                    match queue.recv_timeout(std::time::Duration::from_millis(10)) {
                        Ok(control) => control,
                        Err(RecvTimeoutError::Timeout) => continue,
                        Err(RecvTimeoutError::Disconnected) => {
                            // Recheck the intent published immediately before close.
                            disconnected = true;
                            continue;
                        }
                    }
                };
                let generating = match &control {
                    Control::Generate { generation_id, .. } => {
                        // This check commits to starting the OS write. Prior
                        // revocation is local. In-flight writes must finish first.
                        if intent.load(Ordering::Acquire) == *generation_id {
                            continue;
                        }
                        Some(*generation_id)
                    }
                    _ => None,
                };
                let result = write_frame(&mut writer, Channel::Control, &Frame::Control(control))
                    .and_then(|_| writer.flush().map_err(io_error));
                let failed = result.is_err();
                if tx.send(result).is_err() || failed {
                    break;
                }
                if generating.is_some() {
                    flushed = generating;
                }
            }
        });
        Self {
            sender,
            queued: std::cell::Cell::new(None),
            cancelled,
            results,
            writer,
        }
    }

    pub fn enqueue(&self, control: Control) -> Result<(), std::sync::mpsc::TrySendError<Control>> {
        use std::sync::mpsc::TrySendError;
        match &control {
            Control::Generate { generation_id, .. } => {
                let id = *generation_id;
                if id == 0
                    || self.queued.get().is_some()
                    || self.cancelled.load(std::sync::atomic::Ordering::Acquire) != 0
                {
                    return Err(TrySendError::Disconnected(control));
                }
                self.sender.try_send(control)?;
                self.queued.set(Some(id));
                Ok(())
            }
            // Raw callers cannot bypass the same ordering and identity checks.
            Control::Cancel { generation_id } => self
                .request_cancel(*generation_id)
                .map_err(|_| TrySendError::Disconnected(control)),
            _ => self.sender.try_send(control),
        }
    }

    /// Intent is independent of queue capacity and remains latched after delivery.
    pub fn request_cancel(&self, generation_id: u64) -> Result<(), ProtocolError> {
        use std::sync::atomic::Ordering;
        if generation_id == 0 || self.queued.get().is_some_and(|id| id != generation_id) {
            return Err(ProtocolError::InvalidIdentity);
        }
        match self
            .cancelled
            .compare_exchange(0, generation_id, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => Ok(()),
            Err(id) if id == generation_id => Ok(()),
            Err(_) => Err(ProtocolError::InvalidIdentity),
        }
    }

    pub fn close(self) -> ClosingControl {
        ClosingControl {
            results: self.results,
            writer: self.writer,
            failed: false,
        }
    }
}

/// Keep receiving write outcomes until the writer has actually stopped.
pub struct ClosingControl {
    results: std::sync::mpsc::Receiver<Result<(), ProtocolError>>,
    writer: std::thread::JoinHandle<()>,
    failed: bool,
}

impl ClosingControl {
    pub fn try_join(mut self) -> Result<Result<(), ProtocolError>, Self> {
        while let Ok(result) = self.results.try_recv() {
            self.failed |= result.is_err();
        }
        if !self.writer.is_finished() {
            return Err(self);
        }
        self.failed |= self.writer.join().is_err();
        while let Ok(result) = self.results.try_recv() {
            self.failed |= result.is_err();
        }
        Ok(if self.failed {
            Err(ProtocolError::Io)
        } else {
            Ok(())
        })
    }
}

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
