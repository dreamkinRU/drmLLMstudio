//! Test-only executable; no CLI model paths or user inference.
#![forbid(unsafe_code)]
fn main() {
    if !(std::env::args_os().count() == 1 || (std::env::args_os().count() == 2 && std::env::args().nth(1).as_deref() == Some("--drmf"))) {
        std::process::exit(2);
    }
    if let Err(e) = drm_llama_native::reference::run() {
        eprintln!("reference failed: {e}");
        std::process::exit(1);
    }
}
