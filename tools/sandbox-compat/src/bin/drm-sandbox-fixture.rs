//! Dedicated trusted CI canary. Never distribute with the desktop.
#![forbid(unsafe_code)]
use std::{fs, io};

const MARKER: &[u8] = b"drm-native-canary-v1";

fn denied<T>(result: io::Result<T>) -> bool {
    matches!(result, Err(e) if e.kind() == io::ErrorKind::PermissionDenied)
}
fn child() -> i32 {
    // All paths are fixed within the exclusively created fixture directory.
    let Ok(cwd) = std::env::current_dir() else { return 10; };
    if cwd.file_name().and_then(|n| n.to_str()) != Some("rw") { return 11; }
    let Some(root) = cwd.parent() else { return 12; };
    let ro = root.join("ro").join("marker.txt");
    let outside = root.join("outside").join("marker.txt");
    if fs::read(&ro).ok().as_deref() != Some(MARKER) { return 21; }
    if fs::write(cwd.join("written.txt"), MARKER).is_err() { return 22; }
    if !denied(fs::OpenOptions::new().write(true).open(&ro)) { return 23; }
    if !denied(fs::File::open(&outside)) { return 24; }
    if !denied(fs::OpenOptions::new().write(true).open(&outside)) { return 25; }
    if std::env::var_os("DRM_HOST_ONLY_CANARY").is_some() { return 26; }
    0
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--fixture-child" {
        std::process::exit(child());
    }
    if args.len() == 1 && args[0] == "--fixture-emergency-child" {
        // Only the CI host can launch this child with a validated Job/token;
        // it does not parse commands or access any host paths.
        std::thread::sleep(std::time::Duration::from_secs(30));
        return;
    }
    let reference = args.len() == 1 && args[0] == "--reference";
    if (!args.is_empty() && !reference) || std::env::var_os("DRM_HOST_ONLY_CANARY").is_none() {
        eprintln!("invalid fixture invocation");
        std::process::exit(2);
    }
    let result = if reference { sandboxrs_windows::drm_reference_fixture() }
        else { sandboxrs_windows::drm_native_fixture() };
    match result {
        Ok(()) => println!("fixture.result=pass"),
        Err(e) => { eprintln!("fixture.result=fail: {e}"); std::process::exit(1); }
    }
}
