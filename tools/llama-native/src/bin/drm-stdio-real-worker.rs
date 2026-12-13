//! CI-only fixed-model real DRMF stdio worker. Not a signed release executable.
//! No user-selected model path, no arguments, no ambient network listener.
//! The host must authenticate model/executable bytes and provide AppContainer isolation.
#[cfg(windows)]
use std::{
    ffi::c_void,
    io::{self, Read},
    ptr,
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::Duration,
};

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn PeekNamedPipe(handle: *mut c_void, buffer: *mut c_void, buffer_size: u32,
        bytes_read: *mut u32, available: *mut u32, bytes_left: *mut u32) -> i32;
}

/// The launcher supplies an inherited AppContainer-specific named-pipe endpoint.
/// `PeekNamedPipe` must not wait for the next byte after generation ends. A
/// separate stream-reader thread uses this adapter, and its owner signals
/// cancellation to unwind the scoped read before the worker can return.
#[cfg(windows)]
struct InterruptibleStdin {
    pipe: usize,
    stdin: io::Stdin,
    closed: Arc<AtomicBool>,
}

#[cfg(windows)]
impl Read for InterruptibleStdin {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() { return Ok(0); }
        loop {
            if self.closed.load(Ordering::Acquire) {
                // The native cancellation receiver recognizes this local
                // teardown I/O error, not a forged peer protocol EOF.
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "local control close"));
            }
            let mut available = 0u32;
            // SAFETY: this is the live inherited stdin named-pipe HANDLE,
            // queried with a NULL buffer; output pointer is initialized.
            let ok = unsafe { PeekNamedPipe(self.pipe as *mut c_void,
                ptr::null_mut(), 0, ptr::null_mut(), &mut available, ptr::null_mut()) };
            if ok == 0 { return Err(io::Error::last_os_error()); }
            if available > 0 {
                return self.stdin.read(buf);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(windows)]
fn serve() -> Result<(), String> {
    if std::env::args_os().count() != 1 {
        return Err("test worker accepts no arguments".into());
    }
    // SAFETY: GetStdHandle only retrieves the process's OS-owned handle.
    let pipe = unsafe { GetStdHandle((-10_i32) as u32) };
    if pipe.is_null() || pipe == usize::MAX as *mut c_void {
        return Err("missing inherited named-pipe stdin".into());
    }
    let closed = Arc::new(AtomicBool::new(false));
    let reader = InterruptibleStdin { pipe: pipe as usize, stdin: io::stdin(), closed: closed.clone() };
    let close_reader = move || closed.store(true, Ordering::Release);
    // Stdout carries only DRMF Text, stderr carries only DRMF Control.
    // Never log arbitrary diagnostics on either stream.
    drm_llama_native::reference::serve_real_stdio_reference(
        reader, close_reader, &mut io::stdout(), &mut io::stderr(),
    )
}

#[cfg(windows)]
fn main() {
    if serve().is_err() { std::process::exit(1); }
}

#[cfg(not(windows))]
fn main() { std::process::exit(2); }
