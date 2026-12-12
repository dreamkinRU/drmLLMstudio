//! Test-only executable; no CLI model paths or user inference.
#![forbid(unsafe_code)]
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() == 4 && args[1] == "--drive-drmf" {
        if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
            std::process::exit(2);
        }
        let result = args[3].to_str().ok_or("invalid prompt".to_owned()).and_then(|prompt|
            drm_llama_native::reference::drive_framed_reference(std::path::Path::new(&args[2]), prompt));
        if let Err(e) = result { eprintln!("{e}"); std::process::exit(1); }
        return;
    }
    if !(std::env::args_os().count() == 1 || (std::env::args_os().count() == 2 && std::env::args().nth(1).as_deref() == Some("--drmf"))) {
        std::process::exit(2);
    }
    if let Err(e) = drm_llama_native::reference::run() {
        eprintln!("reference failed: {e}");
        std::process::exit(1);
    }
}
