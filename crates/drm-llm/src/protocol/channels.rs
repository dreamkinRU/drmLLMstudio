use super::frame::{read_frame, write_frame};
use super::types::{io_error, Channel, Control, Frame, ProtocolError};
use std::io::{Read, Write};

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
