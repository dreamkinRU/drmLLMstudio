//! Dedicated, never-distributed CI invocation of sandboxrs production launcher.
#![forbid(unsafe_code)]

fn decode_sha(value: &str) -> Result<[u8; 32], String> {
    if value.len() != 64 || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid sha256".into());
    }
    let mut sha = [0u8; 32];
    for (i, dst) in sha.iter_mut().enumerate() {
        *dst = u8::from_str_radix(&value[2 * i..2 * i + 2], 16)
            .map_err(|e| e.to_string())?;
    }
    Ok(sha)
}

fn run() -> Result<(), String> {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") ||
       std::env::args_os().count() != 1 {
        return Err("CI-only production stdio fixture".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var("DRM_STDIO_STAGE").map_err(|_| "missing stage")?);
    let worker = decode_sha(
        &std::env::var("DRM_STDIO_WORKER_SHA256").map_err(|_| "missing worker SHA")?)?;
    // Test-only fixed reference GGUF hash, from pinned prepare_reference.py.
    let model = decode_sha("047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b")?;
    sandboxrs_windows::drm_production_stdio_acceptance(&root, worker, model)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("production stdio acceptance failed: {e}");
        std::process::exit(1);
    }
}
