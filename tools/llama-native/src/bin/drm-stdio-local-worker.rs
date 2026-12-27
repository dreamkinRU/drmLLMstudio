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
    fn ReadFile(
        handle: *mut c_void, buffer: *mut c_void, size: u32,
        read: *mut u32, overlapped: *mut c_void,
    ) -> i32;
}

#[cfg(windows)]
struct InterruptibleStdin {
    pipe: usize,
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
            if ok == 0 {
                let error = io::Error::last_os_error();
                // A closed write end is a normal EOF, not a read failure.
                if error.kind() == io::ErrorKind::BrokenPipe { return Ok(0); }
                return Err(error);
            }
            if available != 0 {
                // PeekNamedPipe observes this exact inherited pipe handle.
                // Reading via std::io::stdin() instead can use a separate
                // buffered/global stdin path and stall a framed DRMF Hello.
                // ReadFile consumes only the verified available bytes.
                let n = buf.len().min(available as usize).min(u32::MAX as usize) as u32;
                let mut received = 0u32;
                let read_ok = unsafe {
                    ReadFile(
                        self.pipe as *mut c_void,
                        buf.as_mut_ptr().cast(),
                        n,
                        &mut received,
                        ptr::null_mut(),
                    )
                };
                if read_ok == 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() == io::ErrorKind::BrokenPipe { return Ok(0); }
                    return Err(error);
                }
                return Ok(received as usize);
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
        closed: Arc::clone(&closed),
    };
    if std::env::var_os("DRM_LOCAL_RESIDENT").as_deref() == Some(std::ffi::OsStr::new("1")) {
        let mut output = io::stdout();
        let result = drm_llama_native::local_resident::serve(reader, &mut output);
        if let Err(ref error) = result {
            let _ = drm_llm::local_wire::send(&mut output, &drm_llm::local_wire::Event::Fatal { error: error.clone() });
        }
        return result;
    }
    let close_reader = move || closed.store(true, Ordering::Release);
    // The local worker must never write plain-text diagnostics to the DRMF
    // stdout/stderr channels. An engineering report uses a separate file
    // explicitly set by the installed-product acceptance harness only.
    let diagnostic = std::env::var_os("DRM_LOCAL_ACCEPT_REPORT")
        .map(std::path::PathBuf::from);
    let result = drm_llama_native::serve_local_staged(
        reader, close_reader, &mut io::stdout(), &mut io::stderr(),
    );
    if let Some(path) = diagnostic {
        // This is a local engineering trace; model path and prompt are not logged.
        use std::io::Write as _;
        if let Ok(mut report) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(report, "{}", match &result {
                Ok(()) => "worker=complete".to_owned(),
                Err(error) => format!("worker=failed stage={error}"),
            });
        }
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
