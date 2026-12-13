//! Host-only, deny-default release admission. Not exposed as Tauri IPC.
//! Trust roots are compiled into the installed host, NEVER supplied at runtime.
//! An unconfigured diagnostic build cannot issue a LaunchPermit.
//! This is an issuance/pinning primitive, not an AppContainer or ACL grant.
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const TRUSTED_POLICY_DIGEST: Option<&str> = option_env!("DRM_TRUSTED_POLICY_SHA256");
const TRUSTED_SOURCE_COMMIT: Option<&str> = option_env!("DRM_TRUSTED_SOURCE_COMMIT");
const MAX_SBOM: usize = 16 * 1024 * 1024;

#[derive(Debug)]
pub struct AdmissionError(pub &'static str);
type Result<T> = std::result::Result<T, AdmissionError>;
fn denied(message: &'static str) -> AdmissionError { AdmissionError(message) }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    schema: u32,
    source_commit: String,
    approved_manifests: Vec<String>,
    revoked_manifests: Vec<String>,
    expires_utc: String,
    revocation_checked_utc: String,
    revocation_fresh_until_utc: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Component {
    name: String,
    bytes: u64,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    release_id: String,
    source_commit: String,
    build_id: String,
    worker: Component,
    model: Component,
    dlls: Vec<Component>,
    sbom_sha256: String,
    expires_utc: String,
}
fn sha(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn hex(value: &str, size: usize) -> bool {
    value.len() == size && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 96
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn utc(value: &str) -> Result<DateTime<Utc>> {
    if !value.ends_with('Z') { return Err(denied("UTC time required")); }
    DateTime::parse_from_rfc3339(value)
        .map(|v| v.with_timezone(&Utc))
        .map_err(|_| denied("invalid UTC time"))
}
fn valid_component(component: &Component, name: Option<&str>) -> Result<()> {
    if !id(&component.name) || component.bytes == 0 || component.bytes > (1u64 << 50)
        || !hex(&component.sha256, 64)
        || name.is_some_and(|expected| component.name != expected) {
        return Err(denied("invalid release component"));
    }
    Ok(())
}
fn approved(policy_bytes: &[u8], manifest_bytes: &[u8], sbom_bytes: &[u8]) -> Result<(Manifest, DateTime<Utc>)> {
    let digest = TRUSTED_POLICY_DIGEST.ok_or(denied("no compiled trusted policy anchor"))?;
    let commit = TRUSTED_SOURCE_COMMIT.ok_or(denied("no compiled source commit anchor"))?;
    if !hex(digest, 64) || !hex(commit, 40) { return Err(denied("invalid compiled trust anchor")); }
    if policy_bytes.is_empty() || policy_bytes.len() > 65536
        || manifest_bytes.is_empty() || manifest_bytes.len() > 65536
        || sbom_bytes.is_empty() || sbom_bytes.len() > MAX_SBOM
        || sha(policy_bytes) != digest { return Err(denied("unapproved release policy")); }
    let policy: Policy = serde_json::from_slice(policy_bytes).map_err(|_| denied("invalid release policy"))?;
    let now = Utc::now();
    if policy.schema != 1 || policy.source_commit != commit
        || utc(&policy.expires_utc)? <= now
        || utc(&policy.revocation_checked_utc)? > now
        || utc(&policy.revocation_fresh_until_utc)? <= now
        || (utc(&policy.revocation_fresh_until_utc)? - utc(&policy.revocation_checked_utc)?)
            > chrono::Duration::hours(24)
        || utc(&policy.revocation_fresh_until_utc)? <= utc(&policy.revocation_checked_utc)?
        || policy.approved_manifests.is_empty() || policy.approved_manifests.len() > 1024
        || policy.revoked_manifests.len() > 1024
    { return Err(denied("policy expired, stale, or incompatible")); }
    let approvals: BTreeSet<_> = policy.approved_manifests.iter().collect();
    let revoked: BTreeSet<_> = policy.revoked_manifests.iter().collect();
    if approvals.len() != policy.approved_manifests.len()
        || revoked.len() != policy.revoked_manifests.len()
        || approvals.iter().any(|s| !hex(s, 64) || revoked.contains(s))
        || revoked.iter().any(|s| !hex(s, 64))
    { return Err(denied("invalid approvals or revocations")); }
    let manifest_hash = sha(manifest_bytes);
    if !approvals.contains(&manifest_hash) || revoked.contains(&manifest_hash) {
        return Err(denied("manifest not approved"));
    }
    let manifest: Manifest = serde_json::from_slice(manifest_bytes).map_err(|_| denied("invalid release manifest"))?;
    if manifest.schema != 1 || manifest.source_commit != commit
        || !id(&manifest.release_id) || !id(&manifest.build_id)
        || utc(&manifest.expires_utc)? <= now
        || !hex(&manifest.sbom_sha256, 64) || sha(sbom_bytes) != manifest.sbom_sha256
        || manifest.dlls.len() > 64 {
        return Err(denied("release manifest invalid or expired"));
    }
    valid_component(&manifest.worker, Some("drm-llama-worker.exe"))?;
    valid_component(&manifest.model, Some("model.gguf"))?;
    let mut names = BTreeSet::new();
    for component in [&manifest.worker, &manifest.model].into_iter().chain(manifest.dlls.iter()) {
        valid_component(component, None)?;
        if !names.insert(component.name.to_ascii_lowercase()) { return Err(denied("duplicate release component")); }
    }
    for dll in &manifest.dlls {
        if !dll.name.to_ascii_lowercase().ends_with(".dll") { return Err(denied("unreviewed DLL name")); }
    }
    let valid_until = utc(&policy.expires_utc)?.min(utc(&policy.revocation_fresh_until_utc)?)
        .min(utc(&manifest.expires_utc)?);
    Ok((manifest, valid_until))
}

/// Portable preflight cannot mint a permit. The Windows-only issuer below owns
/// the staged directory and retains the actual Win32 handles.
pub fn anchor_configured() -> bool {
    TRUSTED_POLICY_DIGEST.is_some_and(|v| hex(v, 64))
        && TRUSTED_SOURCE_COMMIT.is_some_and(|v| hex(v, 40))
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::{fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle};
    const REPARSE: u32 = 0x400;
    const DIRECTORY: u32 = 0x10;
    const BACKUP: u32 = 0x0200_0000;
    const OPEN_REPARSE: u32 = 0x0020_0000;
    const FILE_READ_ATTRIBUTES: u32 = 0x80;

    #[repr(C)]
    #[derive(Copy, Clone, PartialEq, Eq)]
    struct Identity { volume: u64, file_id: [u8; 16] }
    #[repr(C)]
    #[derive(Default)]
    struct Basic { created: i64, accessed: i64, written: i64, changed: i64, attributes: u32 }
    #[repr(C)]
    #[derive(Default)]
    struct Standard { allocation: i64, eof: i64, links: u32, deleted: u8, directory: u8 }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(handle: *mut c_void, kind: i32,
            output: *mut c_void, size: u32) -> i32;
        fn GetFinalPathNameByHandleW(handle: *mut c_void,
            output: *mut u16, count: u32, flags: u32) -> u32;
    }
    fn query<T>(file: &File, kind: i32, out: &mut T) -> Result<()> {
        if unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), kind,
            (out as *mut T).cast(), std::mem::size_of::<T>() as u32) } == 0 {
            Err(denied("Windows file identity query failed"))
        } else { Ok(()) }
    }
    fn identity(file: &File, path: &Path, directory: bool) -> Result<Identity> {
        let mut basic = Basic::default();
        query(file, 0, &mut basic)?;
        if basic.attributes & REPARSE != 0 || (basic.attributes & DIRECTORY != 0) != directory {
            return Err(denied("reparse point or wrong file type"));
        }
        let count = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), std::ptr::null_mut(), 0, 0) };
        if !(1..=32767).contains(&count) { return Err(denied("unavailable final path")); }
        let mut buffer = vec![0u16; count as usize + 1];
        let size = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), buffer.as_mut_ptr(), buffer.len() as u32, 0) };
        if size == 0 || size as usize >= buffer.len() { return Err(denied("invalid final path")); }
        let final_name = String::from_utf16(&buffer[..size as usize]).map_err(|_| denied("non-Unicode final path"))?;
        let normalized = final_name.strip_prefix(r"\\?\").ok_or(denied("nonlocal final path"))?;
        if normalized.starts_with(r"UNC\") || !normalized.eq_ignore_ascii_case(
            &path.to_str().ok_or(denied("non-Unicode stage path"))?.replace('/', "\\")) {
            return Err(denied("stage file pathname changed"));
        }
        let mut result = Identity { volume: 0, file_id: [0; 16] };
        query(file, 18, &mut result)?;
        Ok(result)
    }
    fn directory(path: &Path) -> Result<File> {
        let file = OpenOptions::new().read(true).access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(3).custom_flags(BACKUP | OPEN_REPARSE)
            .open(path).map_err(|_| denied("cannot pin staging directory"))?;
        identity(&file, path, true)?;
        Ok(file)
    }
    fn component(path: &Path) -> Result<File> {
        let file = OpenOptions::new().read(true).share_mode(1)
            .custom_flags(OPEN_REPARSE)
            .open(path).map_err(|_| denied("cannot pin stage component"))?;
        identity(&file, path, false)?;
        let mut standard = Standard::default();
        query(&file, 1, &mut standard)?;
        if standard.links != 1 || standard.deleted != 0 || standard.directory != 0 {
            return Err(denied("hardlinked or deleted component"));
        }
        Ok(file)
    }
    fn hash_file(file: &mut File, expected: &Component) -> Result<()> {
        let length = file.metadata().map_err(|_| denied("component metadata failed"))?.len();
        if length != expected.bytes { return Err(denied("component size mismatch")); }
        file.seek(SeekFrom::Start(0)).map_err(|_| denied("component seek failed"))?;
        let mut sha = Sha256::new();
        let mut buf = [0u8; 65536];
        loop {
            let count = file.read(&mut buf).map_err(|_| denied("component read failed"))?;
            if count == 0 { break; }
            sha.update(&buf[..count]);
        }
        if format!("{:x}", sha.finalize()) != expected.sha256 {
            return Err(denied("component SHA-256 mismatch"));
        }
        Ok(())
    }
    struct PinnedFile { path: PathBuf, identity: Identity, expected: Component, file: File }
    struct PinnedDir { path: PathBuf, identity: Identity, file: File }
    struct Staging {
        root: PathBuf,
        directories: Vec<PinnedDir>,
        files: Vec<PinnedFile>,
    }
    impl Staging {
        fn pin_directory(&mut self, path: PathBuf) -> Result<()> {
            let file = directory(&path)?;
            let id = identity(&file, &path, true)?;
            if self.directories.iter().any(|d| d.identity == id) {
                return Err(denied("aliased staging directory"));
            }
            self.directories.push(PinnedDir { path, identity: id, file });
            Ok(())
        }
        fn check(&mut self) -> Result<()> {
            for dir in &self.directories {
                if identity(&dir.file, &dir.path, true)? != dir.identity
                    || identity(&directory(&dir.path)?, &dir.path, true)? != dir.identity {
                    return Err(denied("directory identity changed"));
                }
            }
            let mut observed = BTreeSet::new();
            for entry in fs::read_dir(self.root.join("ro")).map_err(|_| denied("RO inventory unavailable"))? {
                let name = entry.map_err(|_| denied("RO inventory failed"))?.file_name()
                    .into_string().map_err(|_| denied("non-Unicode RO entry"))?;
                if !observed.insert(name) { return Err(denied("duplicate RO entry")); }
            }
            if observed != self.files.iter().map(|f| f.expected.name.clone()).collect() {
                return Err(denied("RO inventory changed"));
            }
            for file in &mut self.files {
                if identity(&file.file, &file.path, false)? != file.identity
                    || identity(&component(&file.path)?, &file.path, false)? != file.identity {
                    return Err(denied("component identity changed"));
                }
                hash_file(&mut file.file, &file.expected)?;
            }
            Ok(())
        }
    }

    /// The issuer creates a NEW staging root, copies only manifest-approved bytes,
    /// pins every ancestor and component, and returns a non-cloneable capability.
    /// No ACL changes or subprocess launch occur here.
    pub struct LaunchPermit(Staging, String, [u8; 32], [u8; 32], DateTime<Utc>);
    pub struct ProtectedSession(Staging, String, [u8; 32], [u8; 32], DateTime<Utc>);
    impl LaunchPermit {
        pub fn consume(self) -> ProtectedSession {
            ProtectedSession(self.0, self.1, self.2, self.3, self.4)
        }
    }
    impl ProtectedSession {
        pub fn root(&self) -> &Path { &self.0.root }
        pub fn expectations(&self) -> (&str, &[u8; 32], &[u8; 32]) {
            (&self.1, &self.2, &self.3)
        }
        /// Must be called immediately before a trusted native AppContainer launch.
        pub fn recheck_before_launch(&mut self) -> Result<()> {
            if Utc::now() >= self.4 { return Err(denied("release authorization expired")); }
            self.0.check()?;
            if Utc::now() >= self.4 { return Err(denied("release authorization expired")); }
            Ok(())
        }
        /// Caller must retain the session through verified Job-wide exit and
        /// exact ACL restoration. Dropping it is NOT an OS security teardown.
    }
    fn decode(value: &str) -> [u8; 32] {
        let mut bytes = [0u8; 32];
        for (i, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
            bytes[i] = u8::from_str_radix(std::str::from_utf8(chunk).unwrap(), 16).unwrap();
        }
        bytes
    }
    fn own_file(path: &Path, expected: &Component) -> Result<PinnedFile> {
        let mut file = component(path)?;
        hash_file(&mut file, expected)?;
        let id = identity(&file, path, false)?;
        Ok(PinnedFile { path: path.into(), identity: id, expected: Component {
            name: expected.name.clone(), bytes: expected.bytes, sha256: expected.sha256.clone(),
        }, file })
    }
    pub fn issue(
        policy: &[u8], manifest: &[u8], sbom: &[u8],
        sources: &BTreeMap<String, PathBuf>, fresh_root: &Path,
    ) -> Result<LaunchPermit> {
        let (release, valid_until) = approved(policy, manifest, sbom)?;
        if !fresh_root.is_absolute() { return Err(denied("absolute private staging path required")); }
        let expected: Vec<&Component> = std::iter::once(&release.worker)
            .chain(std::iter::once(&release.model)).chain(release.dlls.iter()).collect();
        if sources.len() != expected.len()
            || expected.iter().any(|component| !sources.contains_key(&component.name)) {
            return Err(denied("source inventory mismatch"));
        }
        // Every source is pinned and verified BEFORE any filesystem mutation.
        let mut source_files = Vec::new();
        for c in &expected {
            let path = &sources[&c.name];
            if !path.is_absolute() { return Err(denied("relative source denied")); }
            source_files.push(own_file(path, c)?);
        }
        // Keep the entire ancestor chain pinned; root must be newly created.
        let mut stage = Staging { root: fresh_root.into(), directories: Vec::new(), files: Vec::new() };
        let mut ancestors: Vec<_> = fresh_root.parent().ok_or(denied("missing stage parent"))?
            .ancestors().map(Path::to_path_buf).collect();
        ancestors.reverse();
        for dir in ancestors { stage.pin_directory(dir)?; }
        fs::create_dir(fresh_root).map_err(|_| denied("stage must be exclusively new"))?;
        // Never clean up automatically after a partially created stage: a
        // hostile path replacement must not make us delete foreign data.
        fs::create_dir(fresh_root.join("ro")).map_err(|_| denied("cannot create private RO"))?;
        fs::create_dir(fresh_root.join("rw")).map_err(|_| denied("cannot create private RW"))?;
        for dir in [fresh_root.to_path_buf(), fresh_root.join("ro"), fresh_root.join("rw")] {
            stage.pin_directory(dir)?;
        }
        for (c, source) in expected.iter().zip(source_files.iter_mut()) {
            source.file.seek(SeekFrom::Start(0)).map_err(|_| denied("source seek failed"))?;
            let destination = fresh_root.join("ro").join(&c.name);
            let mut output = OpenOptions::new().write(true).create_new(true)
                .open(&destination).map_err(|_| denied("exclusive copy failed"))?;
            std::io::copy(&mut source.file, &mut output).map_err(|_| denied("component copy failed"))?;
            output.flush().map_err(|_| denied("component flush failed"))?;
            output.sync_all().map_err(|_| denied("component sync failed"))?;
            drop(output);
            stage.files.push(own_file(&destination, c)?);
        }
        let observed_root: BTreeSet<_> = fs::read_dir(fresh_root)
            .map_err(|_| denied("cannot read staged root"))?
            .map(|entry| entry.map_err(|_| denied("root entry failed"))
                .and_then(|e| e.file_name().into_string().map_err(|_| denied("root entry name failed"))))
            .collect::<Result<_>>()?;
        if observed_root != BTreeSet::from(["ro".to_string(), "rw".to_string()])
            || fs::read_dir(fresh_root.join("rw")).map_err(|_| denied("RW inventory unavailable"))?.next().is_some() {
            return Err(denied("unexpected staged entries"));
        }
        stage.check()?;
        // Never issue an already-expired permit after a long model copy.
        if Utc::now() >= valid_until { return Err(denied("release expired during staging")); }
        Ok(LaunchPermit(stage, release.build_id, decode(&release.worker.sha256), decode(&release.model.sha256), valid_until))
    }
}
#[cfg(windows)]
pub use native::{issue, LaunchPermit, ProtectedSession};

#[cfg(not(windows))]
pub fn deny_non_windows_release() -> Result<()> { Err(denied("Windows native permit required")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_build_is_not_an_authority() {
        if !anchor_configured() {
            assert!(approved(b"{}", b"{}", b"{}").is_err());
        }
    }
    #[test]
    fn component_path_is_fixed_and_safe() {
        let component = Component { name: "../model.gguf".into(), bytes: 42, sha256: "a".repeat(64) };
        assert!(valid_component(&component, None).is_err());
    }
}
