//! Product First local CPU GGUF worker. This is a separate, unisolated user
//! process and MUST NOT be represented as a protected AppContainer release.
//! The host supplies a private ro/model.gguf + rw staging layout. DRMF protocol
//! and actual llama.cpp decoding are shared with the protected candidate.
#[cfg(windows)]
use std::{
    ffi::c_void,
    io::{self, Read},
    ptr,
    sync::{atomic::{AtomicBool, Ordering}, Arc},
    time::Duration,
};

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn PeekNamedPipe(
        handle: *mut c_void, buffer: *mut c_void, size: u32,
        read: *mut u32, available: *mut u32, left: *mut u32,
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
        if buf.is_empty() { return Ok(0); }
        loop {
            if self.closed.load(Ordering::Acquire) {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "local close"));
            }
            let mut available = 0u32;
            let ok = unsafe {
                PeekNamedPipe(
                    self.pipe as *mut c_void, ptr::null_mut(), 0,
                    ptr::null_mut(), &mut available, ptr::null_mut(),
                )
            };
            if ok == 0 { return Err(io::Error::last_os_error()); }
            if available != 0 {
                let n = buf.len().min(available as usize);
                return self.stdin.read(&mut buf[..n]);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(windows)]
fn serve() -> Result<(), String> {
    if std::env::args_os().count() != 1 {
        return Err("local worker accepts no arguments".into());
    }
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
    // The local worker must never write plain-text diagnostics to the DRMF
    // stdout/stderr channels. An engineering report uses a separate file
    // explicitly set by the installed-product acceptance harness only.
    let diagnostic = std::env::var_os("DRM_LOCAL_ACCEPT_REPORT")
        .map(std::path::PathBuf::from);
    let result = drm_llama_native::serve_protected_staged_cpu(
        reader, close_reader, &mut io::stdout(), &mut io::stderr(),
    );
    if let Some(path) = diagnostic {
        // This is a local engineering trace; model path and prompt are not logged.
        let _ = std::fs::write(path, match &result {
            Ok(()) => "worker=complete".to_owned(),
            Err(error) => format!("worker=failed stage={error}"),
        });
    }
    result
}

#[cfg(windows)]
fn main() {
    if serve().is_err() { std::process::exit(1); }
}

#[cfg(not(windows))]
fn main() {
    std::process::exit(2);
}
