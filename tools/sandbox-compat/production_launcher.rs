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
    worker_sha256: [u8; 32], model_sha256: [u8; 32],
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
    let _worker_guard = verify_digest(&worker, worker_sha256)?;
    let _model_guard = verify_digest(&model, model_sha256)?;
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

 // Windows CNG SHA-256; no external executable or new Cargo dependency.
fn verify_digest(path: &Path, expected: [u8; 32]) -> Result<fs::File, String> {
    use std::{ffi::c_void, io::Read, ptr::null_mut};
    type Handle = *mut c_void;
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptOpenAlgorithmProvider(h: *mut Handle, alg: *const u16, implementation: *const u16, flags: u32) -> i32;
        fn BCryptCreateHash(alg: Handle, hash: *mut Handle, object: *mut u8, object_len: u32, secret: *mut u8, secret_len: u32, flags: u32) -> i32;
        fn BCryptHashData(hash: Handle, input: *mut u8, len: u32, flags: u32) -> i32;
        fn BCryptFinishHash(hash: Handle, output: *mut u8, len: u32, flags: u32) -> i32;
        fn BCryptDestroyHash(hash: Handle) -> i32;
        fn BCryptCloseAlgorithmProvider(alg: Handle, flags: u32) -> i32;
    }
    struct Algorithm(Handle);
    impl Drop for Algorithm { fn drop(&mut self) { unsafe { BCryptCloseAlgorithmProvider(self.0, 0); } } }
    struct Hash(Handle);
    impl Drop for Hash { fn drop(&mut self) { unsafe { BCryptDestroyHash(self.0); } } }
    fn check(status: i32) -> Result<(), String> {
        if status < 0 { Err(format!("CNG status {status:#x}")) } else { Ok(()) }
    }
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_SHARE_READ only: retain the verified file handle until scope exit.
    let mut file = fs::OpenOptions::new().read(true).share_mode(1).open(path).map_err(err)?;
    let name: Vec<u16> = "SHA256".encode_utf16().chain(Some(0)).collect();
    let mut alg = null_mut();
    unsafe { check(BCryptOpenAlgorithmProvider(&mut alg, name.as_ptr(), std::ptr::null(), 0))?; }
    let alg = Algorithm(alg);
    let mut hash = null_mut();
    unsafe { check(BCryptCreateHash(alg.0, &mut hash, null_mut(), 0, null_mut(), 0, 0))?; }
    let hash = Hash(hash);
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(err)?;
        if n == 0 { break; }
        unsafe { check(BCryptHashData(hash.0, buffer.as_mut_ptr(), n as u32, 0))?; }
    }
    let mut actual = [0u8; 32];
    unsafe { check(BCryptFinishHash(hash.0, actual.as_mut_ptr(), 32, 0))?; }
    if actual != expected { return Err("component SHA-256 mismatch".into()); }
    Ok(file)
}

#[cfg(test)]
#[test]
fn sha256_known_vector_and_write_exclusion() {
    let path = std::env::temp_dir().join(format!("drm-hash-{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
    fs::write(&path, b"abc").unwrap();
    let expected = [0xba,0x78,0x16,0xbf,0x8f,0x01,0xcf,0xea,0x41,0x41,0x40,0xde,0x5d,0xae,0x22,0x23,0xb0,0x03,0x61,0xa3,0x96,0x17,0x7a,0x9c,0xb4,0x10,0xff,0x61,0xf2,0x00,0x15,0xad];
    let guard = verify_digest(&path, expected).unwrap();
    assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
    assert!(fs::remove_file(&path).is_err());
    drop(guard);
    assert!(verify_digest(&path, [0; 32]).is_err());
    fs::remove_file(path).unwrap();
}
