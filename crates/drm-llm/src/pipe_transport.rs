//! Scoped pipe transport. The owner must terminate the process scope on error
//! before joining the I/O threads, so blocked OS pipe operations are released.
use crate::{
    launcher_exchange::DeadlineTransport,
    protocol::{read_frame, write_frame, Channel, Control, Frame},
};
use std::{
    io::{Read, Write},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError},
    thread,
    time::{Duration, Instant},
};

type Incoming = Result<Option<Frame>, String>;
type Outgoing = (Frame, SyncSender<Result<(), String>>);

pub struct PipeTransport<'a> {
    cancelled: &'a dyn Fn() -> bool,
    input: Option<SyncSender<Outgoing>>,
    control: Receiver<Incoming>,
    text: Receiver<Incoming>,
    pending_terminal: Option<Incoming>,
}

fn reader<R: Read>(mut pipe: R, channel: Channel, tx: SyncSender<Incoming>) {
    loop {
        let frame = read_frame(&mut pipe, channel).map_err(|e| format!("{e:?}"));
        let done = !matches!(&frame, Ok(Some(_)));
        if tx.send(frame).is_err() || done {
            break;
        }
    }
}

impl PipeTransport<'_> {
    pub fn scoped<'scope, 'env: 'scope>(
        scope: &'scope thread::Scope<'scope, 'env>,
        mut input: impl Write + Send + 'scope,
        control: impl Read + Send + 'scope,
        text: impl Read + Send + 'scope,
    ) -> Self {
        let (input_tx, input_rx) = mpsc::sync_channel::<Outgoing>(1);
        let (control_tx, control_rx) = mpsc::sync_channel(4);
        let (text_tx, text_rx) = mpsc::sync_channel(16);
        scope.spawn(move || {
            while let Ok((frame, ack)) = input_rx.recv() {
                let result = write_frame(&mut input, Channel::Control, &frame)
                    .map_err(|e| format!("{e:?}"))
                    .and_then(|_| input.flush().map_err(|e| e.to_string()));
                let failed = result.is_err();
                if ack.send(result).is_err() || failed {
                    break;
                }
            }
        });
        scope.spawn(move || reader(control, Channel::Control, control_tx));
        scope.spawn(move || reader(text, Channel::Text, text_tx));
        Self {
            cancelled: &|| false,
            input: Some(input_tx),
            control: control_rx,
            text: text_rx,
            pending_terminal: None,
        }
    }
}

fn remaining(deadline: Instant) -> Result<Duration, String> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| "pipe deadline exceeded".into())
}

fn wait_cancelled<T>(
    rx: &Receiver<T>,
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> Result<T, String> {
    loop {
        if cancelled() {
            return Err("exchange cancelled".into());
        }
        match rx.recv_timeout(remaining(deadline)?.min(Duration::from_millis(20))) {
            Ok(value) => return Ok(value),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
}

impl DeadlineTransport for PipeTransport<'_> {
    fn send(&mut self, frame: Frame, deadline: Instant) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut item = (frame, tx);
        let input = self.input.as_ref().ok_or("input closed")?;
        loop {
            if (self.cancelled)() {
                return Err("exchange cancelled".into());
            }
            let left = remaining(deadline)?;
            match input.try_send(item) {
                Ok(()) => break,
                Err(TrySendError::Full(value)) => {
                    item = value;
                    thread::sleep(left.min(Duration::from_millis(2)));
                }
                Err(TrySendError::Disconnected(_)) => return Err("writer disconnected".into()),
            }
        }
        wait_cancelled(&rx, deadline, self.cancelled)?
    }
    fn receive(&mut self, channel: Channel, deadline: Instant) -> Incoming {
        if channel == Channel::Control {
            if let Some(terminal) = self.pending_terminal.take() {
                return terminal;
            }
            return wait_cancelled(&self.control, deadline, self.cancelled)?;
        }
        // The worker writes Terminal on an independent control pipe, then
        // waits for host stdin EOF before exiting. Waiting for stdout EOF
        // *before* closing stdin deadlocks both sides, even after decoding.
        // On Terminal, close only host input; keep draining text until its
        // real EOF, then validate the exact Terminal watermark upstream.
        loop {
            if (self.cancelled)() {
                return Err("exchange cancelled".into());
            }
            match self
                .text
                .recv_timeout(remaining(deadline)?.min(Duration::from_millis(20)))
            {
                Ok(frame) => return frame,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("text reader disconnected".into())
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if self.pending_terminal.is_none() {
                match self.control.try_recv() {
                    Ok(frame @ Ok(Some(Frame::Control(Control::Terminal { .. })))) => {
                        self.pending_terminal = Some(frame);
                        // Releases the owned writer thread's stdin handle.
                        self.input.take();
                    }
                    Ok(_) => return Err("unexpected control before text EOF".into()),
                    Err(TryRecvError::Disconnected) => {
                        return Err("control reader disconnected".into());
                    }
                    Err(TryRecvError::Empty) => {}
                }
            }
        }
    }
    fn close_input(&mut self) -> Result<(), String> {
        self.input.take();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[test]
    fn terminal_closes_host_input_before_waiting_for_real_text_eof() {
        use crate::protocol::{Capability, Control, TerminalState, VERSION};
        use std::{
            io::Read,
            net::{TcpListener, TcpStream},
            time::Duration,
        };

        fn pair() -> (TcpStream, TcpStream) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, _) = listener.accept().unwrap();
            (client, server)
        }
        let (host_input, mut worker_input) = pair();
        let (host_control, mut worker_control) = pair();
        let (host_text, mut worker_text) = pair();
        worker_input
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let worker = thread::spawn(move || {
            assert!(matches!(
                read_frame(&mut worker_input, Channel::Control).unwrap(),
                Some(Frame::Control(Control::Hello { .. }))
            ));
            write_frame(
                &mut worker_control,
                Channel::Control,
                &Frame::Control(Control::HelloAck {
                    version: VERSION,
                    build_id: "trusted".into(),
                    capabilities: vec![Capability::Generate, Capability::Cancel],
                }),
            )
            .unwrap();
            use std::io::Write;
            worker_control.flush().unwrap();
            assert!(matches!(
                read_frame(&mut worker_input, Channel::Control).unwrap(),
                Some(Frame::Control(Control::Generate { .. }))
            ));
            write_frame(
                &mut worker_text,
                Channel::Text,
                &Frame::Text {
                    generation_id: 1,
                    sequence: 1,
                    text: "answer".into(),
                },
            )
            .unwrap();
            worker_text.flush().unwrap();
            write_frame(
                &mut worker_control,
                Channel::Control,
                &Frame::Control(Control::Terminal {
                    generation_id: 1,
                    through_sequence: 1,
                    state: TerminalState::Completed,
                }),
            )
            .unwrap();
            worker_control.flush().unwrap();
            // The worker cannot close stdout until the host closes input.
            assert!(worker_input.read(&mut [0u8; 1]).unwrap() == 0);
        });
        let result = exchange_streamed_owned(
            host_input,
            host_control,
            host_text,
            "trusted",
            "prompt",
            1,
            8,
            Instant::now() + Duration::from_secs(3),
            || false,
            |_| Ok(()),
            |_| worker.join().map_err(|_| "worker panicked".to_string()),
        );
        assert_eq!(result, Ok("answer".into()));
    }

    #[test]
    fn independent_channels_and_expired_deadline() {
        let mut bytes = Vec::new();
        let frame = Frame::Text {
            generation_id: 1,
            sequence: 1,
            text: "ok".into(),
        };
        write_frame(&mut bytes, Channel::Text, &frame).unwrap();
        thread::scope(|scope| {
            let mut pipe = PipeTransport::scoped(
                scope,
                Vec::new(),
                Cursor::new(Vec::<u8>::new()),
                Cursor::new(bytes),
            );
            assert!(pipe.receive(Channel::Text, Instant::now()).is_err());
            let deadline = Instant::now() + Duration::from_secs(2);
            assert_eq!(pipe.receive(Channel::Text, deadline).unwrap(), Some(frame));
            assert_eq!(pipe.receive(Channel::Control, deadline).unwrap(), None);
            assert_eq!(pipe.receive(Channel::Text, deadline).unwrap(), None);
            pipe.close_input().unwrap();
        });
    }
}

/// Run the gated exchange with mandatory scope cleanup before joining I/O.
/// The supplied cleanup must terminate the entire OS process scope and
/// confirm exit, or fail closed by aborting the owning process.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
pub fn exchange_owned(
    input: impl Write + Send,
    control: impl Read + Send,
    text: impl Read + Send,
    build: &str,
    prompt: &str,
    generation: u64,
    tokens: u32,
    deadline: Instant,
    cancelled: impl Fn() -> bool,
    cleanup: impl FnOnce(bool) -> Result<(), String>,
) -> Result<String, String> {
    exchange_streamed_owned(
        input,
        control,
        text,
        build,
        prompt,
        generation,
        tokens,
        deadline,
        cancelled,
        |_| Ok(()),
        cleanup,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn exchange_streamed_owned(
    input: impl Write + Send,
    control: impl Read + Send,
    text: impl Read + Send,
    build: &str,
    prompt: &str,
    generation: u64,
    tokens: u32,
    deadline: Instant,
    cancelled: impl Fn() -> bool,
    on_delta: impl FnMut(&str) -> Result<(), String>,
    cleanup: impl FnOnce(bool) -> Result<(), String>,
) -> Result<String, String> {
    thread::scope(|scope| {
        let mut transport = PipeTransport::scoped(scope, input, control, text);
        transport.cancelled = &cancelled;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::launcher_exchange::exchange_with_delta(
                &mut transport,
                build,
                prompt,
                generation,
                tokens,
                deadline,
                &cancelled,
                on_delta,
            )
        }));
        drop(transport);
        // Even a successful exchange must confirm process scope exit.
        if !matches!(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                cleanup(matches!(&result, Ok(Ok(_))))
            })),
            Ok(Ok(()))
        ) {
            std::process::abort();
        }
        match result {
            Ok(result) => result,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

#[cfg(all(test, windows))]
#[test]
fn blocked_worker_is_terminated_before_join() {
    use std::process::{Command, Stdio};
    let mut child = Command::new("cmd.exe")
        .args(["/D", "/Q", "/C", "set /p first= & set /p second="])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let input = child.stdin.take().unwrap();
    let control = child.stdout.take().unwrap();
    let text = child.stderr.take().unwrap();
    let start = Instant::now();
    let result = exchange_owned(
        input,
        control,
        text,
        "trusted",
        "prompt",
        1,
        8,
        start + Duration::from_secs(30),
        || start.elapsed() >= Duration::from_millis(200),
        |_| {
            // Reap the child even if terminating it fails.
            let killed = child.kill();
            let waited = child.wait();
            waited.map_err(|e| e.to_string())?;
            killed.map_err(|e| e.to_string())?;
            Ok(())
        },
    );
    assert_eq!(result, Err("exchange cancelled".into()));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[cfg(test)]
#[test]
fn exchange_panic_runs_cleanup_before_unwind() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let cleaned = AtomicBool::new(false);
    let result = std::panic::catch_unwind(|| {
        let _ = exchange_owned(
            Vec::new(),
            std::io::empty(),
            std::io::empty(),
            "trusted",
            "prompt",
            1,
            8,
            Instant::now() + Duration::from_secs(1),
            || panic!("cancel callback panic"),
            |_| {
                cleaned.store(true, Ordering::SeqCst);
                Ok(())
            },
        );
    });
    assert!(result.is_err());
    assert!(cleaned.load(Ordering::SeqCst));
}

#[cfg(test)]
#[test]
fn cancellation_interrupts_pending_receive_without_eof() {
    let (_tx, rx) = mpsc::sync_channel::<Incoming>(1);
    let start = Instant::now();
    let result = wait_cancelled(&rx, start + Duration::from_secs(5), &|| {
        start.elapsed() >= Duration::from_millis(50)
    });
    assert_eq!(result, Err("exchange cancelled".into()));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[cfg(test)]
#[test]
fn cancellation_interrupts_pending_write_ack() {
    let (_tx, rx) = mpsc::sync_channel::<Result<(), String>>(1);
    let start = Instant::now();
    let result = wait_cancelled(&rx, start + Duration::from_secs(5), &|| {
        start.elapsed() >= Duration::from_millis(50)
    });
    assert_eq!(result, Err("exchange cancelled".into()));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[cfg(test)]
#[test]
fn blocked_write_is_released_by_owned_cleanup() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct BlockedWriter<'a> {
        entered: &'a AtomicBool,
        released: &'a AtomicBool,
    }
    impl Write for BlockedWriter<'_> {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            self.entered.store(true, Ordering::Release);
            while !self.released.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(1));
            }
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let entered = AtomicBool::new(false);
    let released = AtomicBool::new(false);
    let start = Instant::now();
    let result = exchange_owned(
        BlockedWriter {
            entered: &entered,
            released: &released,
        },
        std::io::empty(),
        std::io::empty(),
        "trusted",
        "prompt",
        1,
        8,
        start + Duration::from_secs(5),
        || entered.load(Ordering::Acquire),
        |completed| {
            released.store(true, Ordering::Release);
            assert!(!completed);
            Ok(())
        },
    );
    assert_eq!(result, Err("exchange cancelled".into()));
    assert!(entered.load(Ordering::Acquire));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[cfg(all(test, windows))]
#[test]
fn windows_pipe_blocked_write_cancel_reaps_child() {
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    const CHILD: &str = "DRM_BLOCKED_PIPE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        thread::sleep(Duration::from_secs(30));
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "windows_pipe_blocked_write_cancel_reaps_child",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    struct SaturatedPipe {
        pipe: std::process::ChildStdin,
        entered: std::sync::Arc<AtomicBool>,
    }
    impl Write for SaturatedPipe {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.entered.store(true, Ordering::Release);
            self.pipe.write_all(&[0; 65536])?;
            self.pipe.write(data)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.pipe.flush()
        }
    }
    let entered = std::sync::Arc::new(AtomicBool::new(false));
    let input = SaturatedPipe {
        pipe: child.stdin.take().unwrap(),
        entered: entered.clone(),
    };
    let start = Instant::now();
    let result = exchange_owned(
        input,
        std::io::empty(),
        std::io::empty(),
        "trusted",
        "prompt",
        1,
        8,
        start + Duration::from_secs(10),
        || entered.load(Ordering::Acquire) && start.elapsed() >= Duration::from_millis(500),
        |completed| {
            let killed = child.kill();
            let waited = child.wait();
            waited.map_err(|e| e.to_string())?;
            killed.map_err(|e| e.to_string())?;
            assert!(!completed);
            Ok(())
        },
    );
    assert_eq!(result, Err("exchange cancelled".into()));
    assert!(entered.load(Ordering::Acquire));
    assert!(!child.wait().unwrap().success());
    assert!(start.elapsed() < Duration::from_secs(5));
}
