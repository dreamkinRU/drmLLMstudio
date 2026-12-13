//! R1.9 candidate: handle-based DACL snapshot and fail-closed restoration.
//!
//! Windows-only, no native compilation/execution evidence. This captures every
//! object in the *known* RO inventory plus all RW entries present before the
//! upstream `compile::apply_grants` walk. New RW entries remain quarantined.
//! No hostile pre-existing writer, rename, or external ACL editor is permitted.
//! The original upstream grant path still needs a first-party Windows review.
use std::{ffi::c_void, fs::{self, File, OpenOptions}, os::windows::{fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle}, path::{Path, PathBuf}, ptr::NonNull};
use super::drm_native_file_identity::PinnedLaunchFiles;

const READ_CONTROL: u32 = 0x0002_0000;
const WRITE_DAC: u32 = 0x0004_0000;
const FILE_READ_ATTRIBUTES: u32 = 0x80;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const REPARSE: u32 = 0x400;
const SE_FILE_OBJECT: u32 = 1;
const DACL_SECURITY_INFORMATION: u32 = 4;
// DACL present/defaulted, auto-inherit request, auto-inherited, protected.
const DACL_CONTROL_MASK: u16 = 0x150c;
const FILE_ID_INFO_CLASS: i32 = 18;
const FILE_STANDARD_INFO_CLASS: i32 = 1;
#[repr(C)]
struct FileStandardInfo { allocation: i64, eof: i64, links: u32, delete_pending: u8, directory: u8 }
const MAX_ENTRIES: usize = 128;

#[repr(C)]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
struct FileIdInfo { volume: u64, id: [u8; 16] }
#[repr(C)]
struct AclHeader { revision: u8, reserved1: u8, size: u16, count: u16, reserved2: u16 }

#[link(name = "advapi32")]
unsafe extern "system" {
    fn GetSecurityInfo(handle: *mut c_void, kind: u32, info: u32,
        owner: *mut *mut c_void, group: *mut *mut c_void,
        dacl: *mut *mut c_void, sacl: *mut *mut c_void,
        descriptor: *mut *mut c_void) -> u32;
    fn SetKernelObjectSecurity(handle: *mut c_void, information: u32,
        descriptor: *mut c_void) -> i32;
    fn GetSecurityDescriptorControl(descriptor: *mut c_void, control: *mut u16,
        revision: *mut u32) -> i32;
    fn GetSecurityDescriptorDacl(descriptor: *mut c_void, present: *mut i32,
        dacl: *mut *mut c_void, defaulted: *mut i32) -> i32;
    fn IsValidSid(sid: *mut c_void) -> i32;
    fn GetLengthSid(sid: *mut c_void) -> u32;
    fn FreeSid(sid: *mut c_void) -> *mut c_void;
}
#[link(name = "userenv")]
unsafe extern "system" {
    fn DeriveAppContainerSidFromAppContainerName(name: *const u16, sid: *mut *mut c_void) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(pointer: *mut c_void) -> *mut c_void;
    fn GetFileInformationByHandleEx(handle: *mut c_void, class: i32,
        data: *mut c_void, size: u32) -> i32;
}

/// The returned self-relative security descriptor owns its DACL pointer.
/// Keep the entire OS allocation alive through SetKernelObjectSecurity; never reconstruct
/// an ACL from `AclBytesInUse` or keep a dangling pointer into a freed buffer.
struct SecurityDescriptor(*mut c_void);
impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        if !self.0.is_null() { unsafe { let _ = LocalFree(self.0); } }
    }
}

struct DerivedSid(NonNull<c_void>);

impl Drop for DerivedSid {
    fn drop(&mut self) {
        unsafe { FreeSid(self.0.as_ptr()); }
    }
}

fn profile_sid(identity: &str) -> Result<Vec<u8>, String> {
    let name: Vec<u16> = identity.encode_utf16().chain([0]).collect();
    let mut sid = std::ptr::null_mut();
    // Userenv allocates the SID and requires FreeSid on success.
    let status = unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &mut sid) };
    if status < 0 {
        return Err(format!("derive AppContainer SID failed: {status:#010x}"));
    }
    let sid = DerivedSid(NonNull::new(sid).ok_or("missing derived AppContainer SID")?);
    if unsafe { IsValidSid(sid.0.as_ptr()) } == 0 {
        return Err("invalid derived AppContainer SID".into());
    }
    let len = unsafe { GetLengthSid(sid.0.as_ptr()) } as usize;
    let bytes = unsafe { std::slice::from_raw_parts(sid.0.as_ptr().cast::<u8>(), len) };
    // Package identity S-1-15-2-x-x-x-x-x-x-x; reject group and capability SIDs.
    if len != 40 || !bytes.starts_with(&[1, 8, 0, 0, 0, 0, 0, 15, 2, 0, 0, 0]) {
        return Err("derived SID is not an AppContainer package identity".into());
    }
    Ok(bytes.to_vec())
}

fn has_package_allow(acl: &[u8], sid: &[u8]) -> Result<bool, String> {
    let header = acl.get(..8).ok_or("truncated DACL header")?;
    let count = u16::from_le_bytes([header[4], header[5]]);
    let mut remaining = &acl[8..];
    let mut matched = false;
    for _ in 0..count {
        let header = remaining.get(..4).ok_or("truncated ACE header")?;
        let size = usize::from(u16::from_le_bytes([header[2], header[3]]));
        if size < 4 || size % 4 != 0 {
            return Err("invalid ACE size".into());
        }
        let ace = remaining.get(..size).ok_or("truncated ACE")?;
        remaining = &remaining[size..];
        // ACCESS_ALLOWED_ACE: header, access mask, then the whole binary SID.
        // INHERIT_ONLY_ACE does not grant access to this object.
        if header[0] == 0 {
            let mask = ace.get(4..8).ok_or("truncated allow ACE mask")?;
            let trustee = ace.get(8..).ok_or("truncated allow ACE SID")?;
            let revision = trustee.first().copied();
            let count = trustee.get(1).copied().unwrap_or(0);
            if revision != Some(1) || count > 15 || trustee.len() != 8 + 4 * usize::from(count) {
                return Err("invalid allow ACE SID length".into());
            }
            matched |= trustee == sid && mask.iter().any(|byte| *byte != 0) && header[1] & 0x08 == 0;
        }
    }
    Ok(matched)
}

fn file_id(file: &File) -> Result<FileIdInfo, String> {
    let mut id = FileIdInfo { volume: 0, id: [0;16] };
    if unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), FILE_ID_INFO_CLASS,
        (&mut id as *mut FileIdInfo).cast(), std::mem::size_of::<FileIdInfo>() as u32) } == 0 {
        return Err(format!("ACL handle FileIdInfo: {}", std::io::Error::last_os_error()));
    }
    Ok(id)
}

fn check_links(file: &File) -> Result<(), String> {
    let mut info: FileStandardInfo = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), FILE_STANDARD_INFO_CLASS,
        (&mut info as *mut FileStandardInfo).cast(), std::mem::size_of::<FileStandardInfo>() as u32) } == 0 {
        return Err(format!("FileStandardInfo: {}", std::io::Error::last_os_error()));
    }
    if info.delete_pending != 0 || (info.directory == 0 && info.links != 1) {
        return Err("hardlink or delete-pending ACL target denied".into());
    }
    Ok(())
}

fn open_acl(path: &Path) -> Result<File, String> {
    let attributes = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if attributes.file_attributes() & REPARSE != 0 {
        return Err(format!("ACL reparse path refused: {}", path.display()));
    }
    OpenOptions::new().read(true)
        .access_mode(READ_CONTROL | WRITE_DAC | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path).map_err(|e| format!("ACL open {}: {e}", path.display()))
}

fn read_descriptor(file: &File) -> Result<(SecurityDescriptor, *mut c_void, Vec<u8>, u16), String> {
    let mut descriptor = std::ptr::null_mut();
    let mut dacl = std::ptr::null_mut();
    let code = unsafe { GetSecurityInfo(file.as_raw_handle(), SE_FILE_OBJECT,
        DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(),
        &mut dacl, std::ptr::null_mut(), &mut descriptor) };
    if code != 0 { return Err(format!("GetSecurityInfo failed: {code}")); }
    let owned = SecurityDescriptor(descriptor);
    if owned.0.is_null() { return Err("missing security descriptor".into()); }
    let mut present = 0;
    let mut defaulted = 0;
    let mut reported_dacl = std::ptr::null_mut();
    if unsafe { GetSecurityDescriptorDacl(owned.0, &mut present, &mut reported_dacl, &mut defaulted) } == 0
        || present == 0 || reported_dacl.is_null() || dacl != reported_dacl {
        // A NULL DACL grants unrestricted access and is never acceptable.
        return Err("missing or null DACL".into());
    }
    let mut control = 0u16;
    let mut revision = 0u32;
    if unsafe { GetSecurityDescriptorControl(owned.0, &mut control, &mut revision) } == 0 {
        return Err("GetSecurityDescriptorControl failed".into());
    }
    let bytes = unsafe {
        // The ACL pointer is produced by Windows and held by the owned descriptor.
        let header = &*(dacl as *const AclHeader);
        let size = usize::from(header.size);
        if !(std::mem::size_of::<AclHeader>()..=65535).contains(&size) {
            return Err("invalid DACL size".into());
        }
        std::slice::from_raw_parts(dacl.cast::<u8>(), size).to_vec()
    };
    Ok((owned, dacl, bytes, control & DACL_CONTROL_MASK))
}

struct Snapshot {
    path: PathBuf,
    file: File,
    id: FileIdInfo,
    descriptor: SecurityDescriptor,
    bytes: Vec<u8>,
    control: u16,
}
impl Snapshot {
    fn capture(path: &Path, pinned: &PinnedLaunchFiles<'_>) -> Result<Self, String> {
        let file = open_acl(path)?;
        pinned.check_acl_target(path, &file)?;
        check_links(&file)?;
        let id = file_id(&file)?;
        let (descriptor, _dacl, bytes, control) = read_descriptor(&file)?;
        Ok(Self {path: path.to_path_buf(), file, id, descriptor, bytes, control})
    }
    fn assert_same_object(&self) -> Result<(), String> {
        // Checking the retained handle alone is tautological: the path could
        // now designate a different object, even while the old handle lives.
        // Reopen by name without following reparse points, and compare both.
        check_links(&self.file)?;
        if file_id(&self.file)? != self.id || file_id(&open_acl(&self.path)?)? != self.id {
            return Err(format!("ACL pathname no longer names pinned object: {}", self.path.display()));
        }
        Ok(())
    }
    fn restore(&self) -> Result<(), String> {
        // Restore the retained object even if its pathname was rebound.
        if file_id(&self.file)? != self.id { return Err("retained ACL identity changed".into()); }
        // Even a no-op security write can alter native inheritance metadata.
        // A failed read must still fall through to an attempted restoration.
        if let Ok((_descriptor, _dacl, bytes, control)) = read_descriptor(&self.file) {
            if bytes == self.bytes && control == self.control {
                return self.assert_same_object();
            }
        }
        // Unlike SetSecurityInfo's ACL-only interface, submit the original
        // self-relative descriptor, including its control bits. Windows may
        // still canonicalize it; exact readback below remains mandatory.
        let status = unsafe { SetKernelObjectSecurity(self.file.as_raw_handle(),
            DACL_SECURITY_INFORMATION, self.descriptor.0) };
        if status == 0 { return Err(format!("SetKernelObjectSecurity {}: {}", self.path.display(), std::io::Error::last_os_error())); }
        self.assert_same_object()?;
        Ok(())
    }
    fn verify_restored(&self) -> Result<(), String> {
        self.assert_same_object()?;
        let (_descriptor, _dacl, bytes, control) = read_descriptor(&self.file)?;
        if bytes != self.bytes || control != self.control {
            return Err(format!("DACL rollback mismatch: {} control before={:#06x} after={:#06x} bytes_equal={}", self.path.display(), self.control, control, bytes == self.bytes));
        }
        Ok(())
    }
}

/// Enumerate *all* currently existing RW children, not just the snapshot set.
/// The owned stage is expected to be quiescent when a grant is installed and
/// after the Job has terminated. New files can inherit an AppContainer ACE and
/// cannot be treated as successfully rolled back without a separate snapshot.
fn rw_inventory(root: &Path) -> Result<Vec<PathBuf>, String> {
    let rw = root.join("rw");
    let mut paths = vec![rw.clone()];
    let mut queue = vec![rw];
    while let Some(dir) = queue.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            if metadata.file_attributes() & REPARSE != 0 {
                return Err("RW reparse or junction object denied".into());
            }
            if !metadata.is_file() && !metadata.is_dir() {
                return Err("non-regular RW entry denied".into());
            }
            paths.push(path.clone());
            if paths.len() > MAX_ENTRIES { return Err("excessive ACL targets".into()); }
            if metadata.is_dir() { queue.push(path); }
        }
    }
    paths.sort();
    Ok(paths)
}

pub(crate) struct NativeAclTransaction {
    root: PathBuf,
    rw_at_capture: Vec<PathBuf>,
    snapshots: Vec<Snapshot>,
    restored: bool,
    armed: bool,
}
impl NativeAclTransaction {
    /// Capture every object the pinned upstream grant routine will modify.
    /// The caller must guarantee an exclusively owned, quiescent staging tree.
    pub(crate) fn capture(root: &Path, pinned: &PinnedLaunchFiles<'_>) -> Result<Self, String> {
        pinned.check()?;
        let rw_at_capture = rw_inventory(root)?;
        let mut paths = vec![root.join("ro"), root.join("ro/drm-llama-worker.exe"),
            root.join("ro/model.gguf")];
        paths.extend(rw_at_capture.iter().cloned());
        if paths.len() > MAX_ENTRIES { return Err("excessive ACL targets".into()); }
        // Snapshot all objects before granting *anything*. Restoring parents
        // before children avoids inherited ACE writes clobbering child rollback.
        let mut snapshots: Vec<Snapshot> = Vec::with_capacity(paths.len());
        for path in paths {
            let next = Snapshot::capture(&path, pinned)?;
            // Hardlinks/aliases may cause multiple DACL modifications and
            // inconsistent recovery of the same underlying security object.
            if snapshots.iter().any(|existing| existing.id == next.id) {
                return Err("aliased ACL targets share Volume ID/File ID".into());
            }
            snapshots.push(next);
        }
        pinned.check()?;
        if rw_inventory(root)? != rw_at_capture {
            return Err("RW inventory changed while capturing ACL snapshot".into());
        }
        Ok(Self { root: root.into(), rw_at_capture, snapshots, restored: false, armed: false })
    }
    pub(crate) fn check_inventory(&self) -> Result<(), String> {
        if rw_inventory(&self.root)? != self.rw_at_capture {
            return Err("RW inventory changed after ACL snapshot; quarantine required".into());
        }
        for snapshot in &self.snapshots { snapshot.assert_same_object()?; }
        Ok(())
    }
    pub(crate) fn arm(&mut self) -> Result<(), String> {
        self.check_inventory()?;
        self.armed = true;
        Ok(())
    }
    pub(crate) fn bind_profile(&self, identity: &str) -> Result<Vec<u8>, String> {
        self.check_inventory()?;
        let sid = profile_sid(identity)?;
        for snapshot in &self.snapshots {
            if has_package_allow(&snapshot.bytes, &sid)? {
                return Err(format!("profile already granted on {}", snapshot.path.display()));
            }
        }
        Ok(sid)
    }
    pub(crate) fn verify_profile_grants(&self, sid: &[u8]) -> Result<(), String> {
        self.check_inventory()?;
        for snapshot in &self.snapshots {
            let (_descriptor, _dacl, bytes, _control) = read_descriptor(&snapshot.file)?;
            if !has_package_allow(&bytes, sid)? {
                return Err(format!("exact profile grant missing on {}", snapshot.path.display()));
            }
        }
        #[cfg(feature = "drm-native-fixture")]
        eprintln!("r1.acl.exact_profile_sid=pass targets={}", self.snapshots.len());
        #[cfg(feature = "drm-native-fixture")]
        if std::env::var("DRM_STDIO_SCENARIO").as_deref() == Ok("post-grant-rw") {
            use std::io::Write;
            let path = self.root.join("rw/post-grant-rw.marker");
            let mut file = OpenOptions::new().write(true).create_new(true)
                .open(&path).map_err(|e| e.to_string())?;
            file.write_all(b"disposable post-grant fixture").map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            drop(file);
            let file = open_acl(&path)?;
            let (_, _, bytes, _) = read_descriptor(&file)?;
            eprintln!("r1.acl.post_grant_rw_created=1 package_allow={}", has_package_allow(&bytes, sid)?);
            // Fixture-only synthetic package SID, never a user SID.
            let package = sid.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join("");
            eprintln!("r1.acl.fixture_package_hex={package}");
            return self.check_inventory();
        }
        Ok(())
    }
    pub(crate) fn restore_or_abort(&mut self) {
        if let Err(error) = self.restore() {
            eprintln!("R1 native ACL transaction must quarantine stage: {error}");
            // Dedicated fixture contract only: no unwinding, no normal return.
            #[cfg(feature = "drm-native-fixture")]
            if std::env::var("DRM_STDIO_SCENARIO").as_deref() == Ok("post-grant-rw")
                && error.contains("RW inventory changed after ACL snapshot")
            {
                eprintln!("r1.acl.fixture_fatal_exit=73");
                std::process::exit(73);
            }
            std::process::abort();
        }
    }
    pub(crate) fn restore(&mut self) -> Result<(), String> {
        if self.restored || !self.armed { return Ok(()); }
        // Even when inventory verification fails, attempt every known DACL
        // restoration before aborting: a denial must not skip cleanup.
        let mut failures = Vec::new();
        if let Err(err) = self.check_inventory() { failures.push(err); }
        // Diagnose whether inheritance drift already exists before rollback.
        // Never treat this observation as a substitute for exact restoration.
        for snapshot in &self.snapshots {
            match read_descriptor(&snapshot.file) {
                Ok((_descriptor, _dacl, bytes, control)) => {
                    eprintln!("r1.acl.before_restore path={} original={:#06x} current={:#06x} bytes_equal={}",
                        snapshot.path.display(), snapshot.control, control, bytes == snapshot.bytes);
                }
                Err(err) => failures.push(err),
            }
        }
        for snapshot in &self.snapshots {
            if let Err(err) = snapshot.restore() { failures.push(err); }
        }
        for snapshot in &self.snapshots {
            if let Err(err) = snapshot.verify_restored() { failures.push(err); }
        }
        if let Err(err) = self.check_inventory() { failures.push(err); }
        if failures.is_empty() { self.restored = true; Ok(()) }
        else { Err(format!("DACL rollback unresolved: {}", failures.join("; "))) }
    }
}
impl Drop for NativeAclTransaction {
    fn drop(&mut self) {
        if self.armed && !self.restored {
            self.restore_or_abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{has_package_allow, profile_sid};

    fn acl_with_ace(sid: &[u8], ace_type: u8, flags: u8, mask: u32) -> Vec<u8> {
        let size = (8 + sid.len()) as u16;
        let mut acl = vec![2, 0];
        acl.extend_from_slice(&(8 + size).to_le_bytes());
        acl.extend_from_slice(&[1, 0, 0, 0, ace_type, flags]);
        acl.extend_from_slice(&size.to_le_bytes());
        acl.extend_from_slice(&mask.to_le_bytes());
        acl.extend_from_slice(sid);
        acl
    }

    #[test]
    fn attributes_only_the_exact_package_allow_ace() {
        let sid = profile_sid("drm-worker-r1-acl-unit").unwrap();
        let other = profile_sid("drm-worker-r1-acl-unit-other").unwrap();
        assert_ne!(sid, other);
        let acl = acl_with_ace(&sid, 0, 0, 1);
        assert_eq!(has_package_allow(&acl, &sid), Ok(true));
        assert_eq!(has_package_allow(&acl, &other), Ok(false));
        let all_packages = [1, 2, 0, 0, 0, 0, 0, 15, 2, 0, 0, 0, 1, 0, 0, 0];
        assert_eq!(has_package_allow(&acl_with_ace(&all_packages, 0, 0, 1), &sid), Ok(false));
        assert_eq!(has_package_allow(&acl_with_ace(&sid, 0, 0x08, 1), &sid), Ok(false));
        assert_eq!(has_package_allow(&acl_with_ace(&sid, 0, 0, 0), &sid), Ok(false));
        assert_eq!(has_package_allow(&acl_with_ace(&sid, 1, 0, 1), &sid), Ok(false));
        assert!(has_package_allow(&acl[..acl.len() - 1], &sid).is_err());
    }
}
