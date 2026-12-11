//! Production launcher candidate. Only an exclusively owned, verified staging
//! directory may be supplied by the trusted host. Never expose this to IPC.
use std::{fs, path::Path, time::{Duration, Instant}};
use std::os::windows::fs::MetadataExt;
use crate::{BackendKind, ResourceLimits, Sandbox, Stdio};
use crate::filesystem::FilesystemPlan;
use super::{build_state, spawn};

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

fn validate_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute() { return Err("relative staging path".into()); }
    for p in path.ancestors() {
        if fs::symlink_metadata(p).map_err(err)?.file_attributes() & 0x400 != 0 {
            return Err("reparse point in staging path".into());
        }
    }
    Ok(())
}

fn validate_limits(memory: u64, timeout: Duration) -> Result<(), String> {
    if memory < 128 * 1024 * 1024 || usize::try_from(memory).is_err()
        || timeout.is_zero() || timeout > Duration::from_secs(300) {
        return Err("invalid worker limits".into());
    }
    Ok(())
}

// Internal only: the caller must own the staging directory and authenticate
// the worker and model before invoking this function. No arbitrary arguments,
// inherited environment, network capabilities or fallback process launch.
#[allow(dead_code)]
pub(crate) fn launch_verified(
    root: &Path, identity: &str, memory: u64, timeout: Duration,
    exchange: impl FnOnce(&mut crate::SandboxChild, Instant) -> Result<(), String>,
) -> Result<(), String> {
    validate_limits(memory, timeout)?;
    if !identity.starts_with("drm-worker-") || identity.len() > 80 ||
        !identity.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err("invalid profile identity".into());
    }
    let rw = root.join("rw");
    let ro = root.join("ro");
    let worker = ro.join("drm-llama-worker.exe");
    let model = ro.join("model.gguf");
    for p in [&rw, &ro, &worker, &model] { validate_path(p)?; }
    if !rw.is_dir() || !ro.is_dir() || !worker.is_file() || !model.is_file() {
        return Err("invalid staging layout".into());
    }
    let plan = FilesystemPlan::compile(&rw, &[ro], &[]).map_err(err)?;
    let state = build_state(identity, &plan).map_err(err)?;
    let profile = state.profile.clone();
    let sandbox = Sandbox::new(rw.clone(), plan, BackendKind::AppContainer,
        identity.into(), ResourceLimits { max_processes: Some(1), max_memory: Some(memory as _) },
        Some(timeout), Some(state));
    let result = (|| {
        let mut child = spawn::spawn(&sandbox, worker.into(), Vec::new(), true,
            Default::default(), Vec::new(), Some(rw), Stdio::Piped,
            Stdio::Piped, Stdio::Piped).map_err(err)?;
        let deadline = Instant::now() + timeout;
        let exchanged = exchange(&mut child, deadline);
        // A late exchange is never accepted as success. The caller still must
        // provide interruptible IO; this is not yet a hard exchange deadline.
        let exchanged = if Instant::now() >= deadline { Err("exchange deadline exceeded".into()) } else { exchanged };
        loop {
            match child.try_wait_scope() {
                Ok(Some(status)) => return exchanged.and_then(|_| {
                    if status.success() { Ok(()) } else { Err("worker failed".into()) }
                }),
                Ok(None) if exchanged.is_ok() && Instant::now() < deadline =>
                    std::thread::sleep(Duration::from_millis(20)),
                _ => break,
            }
        }
        let _ = child.kill();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if matches!(child.try_wait_scope(), Ok(Some(_))) { break; }
            if Instant::now() >= deadline { std::process::abort(); }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err("worker exchange or scope failed".into())
    })();
    let deleted = profile.delete().map_err(err);
    drop(sandbox);
    result.and(deleted.map(|_| ()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_limits() {
        assert!(validate_limits(0, Duration::from_secs(1)).is_err());
        assert!(validate_limits(512 * 1024 * 1024, Duration::ZERO).is_err());
        assert!(validate_limits(512 * 1024 * 1024, Duration::from_secs(301)).is_err());
        assert!(validate_limits(512 * 1024 * 1024, Duration::from_secs(30)).is_ok());
    }
    #[test]
    fn rejects_relative_paths() {
        assert!(validate_path(Path::new("rw")).is_err());
    }
}
