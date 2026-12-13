//! Protected-launch candidate for staged CPU GGUF generation over DRMF.
//! The caller MUST establish release trust and an AppContainer/Job boundary.
//! This executable intentionally has no user-model path or host-side launcher.
#[cfg(windows)]
use std::{
    ffi::c_void,
    io::{self, Read},
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn PeekNamedPipe(
        handle: *mut c_void,
        buffer: *mut c_void,
        buffer_size: u32,
        bytes_read: *mut u32,
        available: *mut u32,
        bytes_left: *mut u32,
    ) -> i32;
}

#[cfg(windows)]
struct InterruptibleStdin {
    pipe: usize,
    stdin: io::Stdin,
    closed: Arc<AtomicBool>,
}

#[cfg(windows)]
impl Read for InterruptibleStdin {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.closed.load(Ordering::Acquire) {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "local control close",
                ));
            }
            let mut available = 0u32;
            // SAFETY: the inherited stdin pipe is an OS-owned HANDLE;
            // no caller buffer is passed and available is initialized.
            let ok = unsafe {
                PeekNamedPipe(
                    self.pipe as *mut c_void,
                    ptr::null_mut(),
                    0,
                    ptr::null_mut(),
                    &mut available,
                    ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            if available > 0 {
                let count = buf.len().min(available as usize);
                return self.stdin.read(&mut buf[..count]);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(windows)]
fn serve() -> Result<(), String> {
    // All admission parameters come from trusted, staged host state.
    if std::env::args_os().count() != 1 {
        return Err("worker does not accept arguments".into());
    }
    // SAFETY: this operation only retrieves the process's inherited handle.
    let pipe = unsafe { GetStdHandle((-10_i32) as u32) };
    if pipe.is_null() || pipe == usize::MAX as *mut c_void {
        return Err("missing inherited control pipe".into());
    }
    let closed = Arc::new(AtomicBool::new(false));
    let reader = InterruptibleStdin {
        pipe: pipe as usize,
        stdin: io::stdin(),
        closed: Arc::clone(&closed),
    };
    let close_reader = move || closed.store(true, Ordering::Release);
    // stdout = DRMF Text; stderr = DRMF Control. Do not write logs.
    drm_llama_native::serve_protected_staged_cpu(
        reader,
        close_reader,
        &mut io::stdout(),
        &mut io::stderr(),
    )
}

#[cfg(windows)]
fn main() {
    if serve().is_err() {
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    std::process::exit(2);
}
