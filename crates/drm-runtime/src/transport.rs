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

use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};

const QUEUE_DEPTH: usize = 8;

/// The host owns the process and must close/reap it before joining pipe threads.
/// No blocking I/O is performed by enqueue or receive polling.
pub struct PipeTransport {
    outgoing: SyncSender<Vec<u8>>,
    incoming: Receiver<io::Result<Option<Vec<u8>>>>,
    writes: Receiver<io::Result<()>>,
    reader: JoinHandle<()>,
    writer: JoinHandle<()>,
}

impl PipeTransport {
    pub fn start<R, W>(mut reader: R, mut writer: W) -> Self
    where
        R: BufRead + Send + 'static,
        W: Write + Send + 'static,
    {
        let (incoming_tx, incoming) = mpsc::sync_channel(QUEUE_DEPTH);
        let (outgoing, outgoing_rx) = mpsc::sync_channel::<Vec<u8>>(QUEUE_DEPTH);
        let (writes_tx, writes) = mpsc::sync_channel(QUEUE_DEPTH);
        let reader = thread::spawn(move || loop {
            let frame = read_frame(&mut reader);
            let terminal = !matches!(&frame, Ok(Some(_)));
            if incoming_tx.send(frame).is_err() || terminal {
                break;
            }
        });
        let writer = thread::spawn(move || {
            while let Ok(frame) = outgoing_rx.recv() {
                let result = write_frame(&mut writer, &frame);
                let failed = result.is_err();
                if writes_tx.send(result).is_err() || failed {
                    break;
                }
            }
        });
        Self {
            outgoing,
            incoming,
            writes,
            reader,
            writer,
        }
    }

    pub fn enqueue(&self, frame: Vec<u8>) -> Result<(), TrySendError<Vec<u8>>> {
        if frame.len() > MAX_FRAME || frame.contains(&b'\n') {
            return Err(TrySendError::Disconnected(frame));
        }
        self.outgoing.try_send(frame)
    }

    pub fn incoming(&self) -> &Receiver<io::Result<Option<Vec<u8>>>> {
        &self.incoming
    }

    pub fn writes(&self) -> &Receiver<io::Result<()>> {
        &self.writes
    }

    /// Call only after the owned process has exited and its pipes are closed.
    pub fn join_after_exit(self) -> thread::Result<()> {
        let Self {
            outgoing,
            incoming,
            writes,
            reader,
            writer,
        } = self;
        drop(outgoing);
        drop(incoming);
        drop(writes);
        let read = reader.join();
        let write = writer.join();
        read.and(write)
    }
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
    fn background_transport_reports_frames_and_eof() {
        let transport = PipeTransport::start(Cursor::new(b"one\ntwo\n"), Vec::new());
        let timeout = std::time::Duration::from_secs(2);
        for expected in [b"one", b"two"] {
            let frame = transport.incoming().recv_timeout(timeout).unwrap().unwrap();
            assert_eq!(frame.unwrap(), expected);
        }
        assert!(transport.incoming().recv_timeout(timeout).unwrap().unwrap().is_none());
        transport.enqueue(b"cancel".to_vec()).unwrap();
        transport.writes().recv_timeout(timeout).unwrap().unwrap();
        transport.join_after_exit().unwrap();
    }

    #[test]
    fn reject_invalid_frames() {
        assert!(read_frame(&mut Cursor::new(b"partial")).is_err());
        assert!(read_frame(&mut Cursor::new(vec![b'x'; MAX_FRAME + 2])).is_err());
        assert!(write_frame(&mut Vec::new(), b"a\nb").is_err());
        assert!(write_frame(&mut Vec::new(), &vec![0; MAX_FRAME + 1]).is_err());
    }
}
