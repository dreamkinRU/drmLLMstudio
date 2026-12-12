//! TRUST-01 content verification primitive. The expected digest must come from
//! trusted, approved build metadata, never from the file or an untrusted manifest.
//! No path lookup, execution, signature verification or authorization in this module.
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

const MAX_EXECUTABLE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExpectedContent {
    pub bytes: u64,
    pub sha256: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VerifyError {
    InvalidExpectation,
    NotRegularFile,
    SizeMismatch,
    DigestMismatch,
    Changed,
    Io,
    UntrustedAcl,
}

/// Evidence for the bytes read from an existing handle, not a launch permit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContentMatch {
    pub bytes: u64,
    pub sha256: [u8; 32],
}

fn verify_reader(
    reader: &mut impl Read,
    expected: ExpectedContent,
) -> Result<ContentMatch, VerifyError> {
    if expected.bytes == 0 || expected.bytes > MAX_EXECUTABLE_BYTES {
        return Err(VerifyError::InvalidExpectation);
    }
    let mut sha = Sha256::new();
    let mut remaining = expected.bytes;
    let mut buffer = [0u8; 64 * 1024];
    while remaining > 0 {
        let count = remaining.min(buffer.len() as u64) as usize;
        let n = reader
            .read(&mut buffer[..count])
            .map_err(|_| VerifyError::Io)?;
        if n == 0 {
            return Err(VerifyError::SizeMismatch);
        }
        sha.update(&buffer[..n]);
        remaining -= n as u64;
    }
    if reader.read(&mut buffer[..1]).map_err(|_| VerifyError::Io)? != 0 {
        return Err(VerifyError::SizeMismatch);
    }
    let actual: [u8; 32] = sha.finalize().into();
    if actual != expected.sha256 {
        return Err(VerifyError::DigestMismatch);
    }
    Ok(ContentMatch {
        bytes: expected.bytes,
        sha256: actual,
    })
}

/// Caller must provide a regular file opened through a trusted file boundary.
/// Reading a matching hash does not prevent concurrent writes or path replacement;
/// the launch adapter must establish actual executable identity and dependencies.
pub fn verify_open_file(
    file: &mut File,
    expected: ExpectedContent,
) -> Result<ContentMatch, VerifyError> {
    if expected.bytes == 0 || expected.bytes > MAX_EXECUTABLE_BYTES {
        return Err(VerifyError::InvalidExpectation);
    }
    let before = file.metadata().map_err(|_| VerifyError::Io)?;
    if !before.is_file() {
        return Err(VerifyError::NotRegularFile);
    }
    if before.len() != expected.bytes {
        return Err(VerifyError::SizeMismatch);
    }
    file.seek(SeekFrom::Start(0)).map_err(|_| VerifyError::Io)?;
    let result = verify_reader(file, expected)?;
    let after = file.metadata().map_err(|_| VerifyError::Io)?;
    if before.len() != after.len() || before.modified().ok() != after.modified().ok() {
        return Err(VerifyError::Changed);
    }
    file.seek(SeekFrom::Start(0)).map_err(|_| VerifyError::Io)?;
    Ok(result)
}

/// Retains a verified Windows file handle with write/delete sharing denied.
/// This is content evidence only: parent directories, ACLs, dependencies and
/// actual process image identity still require independent verification.
#[cfg(windows)]
pub struct LockedExecutable {
    file: File,
    content: ContentMatch,
    ancestors: Vec<File>,
}

#[cfg(windows)]
impl LockedExecutable {
    pub fn open(path: &std::path::Path, expected: ExpectedContent) -> Result<Self, VerifyError> {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        let ancestors = lock_ancestors(path)?;
        // FILE_SHARE_READ; FILE_FLAG_OPEN_REPARSE_POINT.
        let mut file = std::fs::OpenOptions::new()
            .access_mode(0x8002_0000)
            .share_mode(1)
            .custom_flags(0x0020_0000)
            .open(path)
            .map_err(|_| VerifyError::Io)?;
        if file
            .metadata()
            .map_err(|_| VerifyError::Io)?
            .file_attributes()
            & 0x400
            != 0
        {
            return Err(VerifyError::NotRegularFile);
        }
        let content = verify_open_file(&mut file, expected)?;
        Ok(Self {
            file,
            content,
            ancestors,
        })
    }

    /// Conservative ACL evidence: only SYSTEM and Administrators may own or
    /// hold mutating allow ACEs. Unsupported ACE types fail closed.
    /// This is a snapshot, not authorization to execute.
    pub fn verify_acl_snapshot(&self) -> Result<(), VerifyError> {
        for handle in self.ancestors.iter().chain(std::iter::once(&self.file)) {
            acl::verify(handle)?;
        }
        Ok(())
    }

    pub fn content(&self) -> ContentMatch {
        self.content
    }

    pub fn handle(&self) -> &File {
        &self.file
    }
}

/// Walk from the local drive root downward, retaining directory handles.
/// Reject device/UNC paths, alternate streams, ambiguous components and
/// reparse points. This does not establish trusted directory ACLs.
#[cfg(windows)]
fn lock_ancestors(path: &std::path::Path) -> Result<Vec<File>, VerifyError> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::path::{Component, Prefix};

    let mut components = path.components();
    if !matches!(
        components.next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
    ) || components.next() != Some(Component::RootDir)
    {
        return Err(VerifyError::InvalidExpectation);
    }
    for component in components {
        let Component::Normal(name) = component else {
            return Err(VerifyError::InvalidExpectation);
        };
        let name = name.to_str().ok_or(VerifyError::InvalidExpectation)?;
        if name.contains(':') || name.ends_with(['.', ' ']) {
            return Err(VerifyError::InvalidExpectation);
        }
    }
    let mut parents: Vec<_> = path.ancestors().skip(1).collect();
    if parents.is_empty() || parents.len() > 128 {
        return Err(VerifyError::InvalidExpectation);
    }
    parents.reverse();
    let mut handles = Vec::with_capacity(parents.len());
    for parent in parents {
        // READ_CONTROL | FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
        // FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT.
        let handle = std::fs::OpenOptions::new()
            .access_mode(0x0002_0080)
            .share_mode(1)
            .custom_flags(0x0220_0000)
            .open(parent)
            .map_err(|_| VerifyError::Io)?;
        let metadata = handle.metadata().map_err(|_| VerifyError::Io)?;
        if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
            return Err(VerifyError::NotRegularFile);
        }
        handles.push(handle);
    }
    Ok(handles)
}

#[cfg(windows)]
mod acl {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::ptr;

    #[link(name = "advapi32")]
    extern "system" {
        fn GetSecurityInfo(
            handle: *mut c_void,
            object_type: u32,
            information: u32,
            owner: *mut *mut c_void,
            group: *mut *mut c_void,
            dacl: *mut *mut c_void,
            sacl: *mut *mut c_void,
            descriptor: *mut *mut c_void,
        ) -> u32;
        fn IsWellKnownSid(sid: *mut c_void, kind: i32) -> i32;
        fn IsValidAcl(acl: *mut c_void) -> i32;
        fn GetAce(acl: *mut c_void, index: u32, ace: *mut *mut c_void) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }

    struct Descriptor(*mut c_void);
    impl Drop for Descriptor {
        fn drop(&mut self) {
            // SAFETY: GetSecurityInfo allocates this descriptor with LocalAlloc.
            unsafe { LocalFree(self.0) };
        }
    }

    fn privileged(sid: *mut c_void) -> bool {
        // SAFETY: caller supplies a SID within a validated security descriptor.
        !sid.is_null() && unsafe { IsWellKnownSid(sid, 22) != 0 || IsWellKnownSid(sid, 26) != 0 }
    }

    // Only read/execute, synchronize and READ_CONTROL are accepted for other
    // trustees. Generic write/all and unknown bits are conservatively denied.
    fn safe_mask(mask: u32) -> bool {
        mask & !0xa012_00a9 == 0
    }

    pub(super) fn verify(file: &File) -> Result<(), VerifyError> {
        let mut owner = ptr::null_mut();
        let mut dacl = ptr::null_mut();
        let mut descriptor = ptr::null_mut();
        // SAFETY: live file handle and valid output pointers; descriptor owns
        // returned owner and DACL pointers until the end of this function.
        let status = unsafe {
            GetSecurityInfo(
                file.as_raw_handle(),
                1,
                5,
                &mut owner,
                ptr::null_mut(),
                &mut dacl,
                ptr::null_mut(),
                &mut descriptor,
            )
        };
        let _descriptor = Descriptor(descriptor);
        if status != 0 || descriptor.is_null() || dacl.is_null() || !privileged(owner) {
            return Err(VerifyError::UntrustedAcl);
        }
        // SAFETY: DACL is owned by the live descriptor and validated before use.
        unsafe {
            if IsValidAcl(dacl) == 0 {
                return Err(VerifyError::UntrustedAcl);
            }
            let count = dacl.cast::<u8>().add(4).cast::<u16>().read_unaligned();
            for index in 0..u32::from(count) {
                let mut ace = ptr::null_mut();
                if GetAce(dacl, index, &mut ace) == 0 || ace.is_null() {
                    return Err(VerifyError::UntrustedAcl);
                }
                let bytes = ace.cast::<u8>();
                let kind = bytes.read();
                let size = bytes.add(2).cast::<u16>().read_unaligned();
                if size < 16 || !matches!(kind, 0 | 1) {
                    return Err(VerifyError::UntrustedAcl);
                }
                if kind == 0 {
                    let mask = bytes.add(4).cast::<u32>().read_unaligned();
                    if !safe_mask(mask) && !privileged(bytes.add(8).cast()) {
                        return Err(VerifyError::UntrustedAcl);
                    }
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    #[test]
    fn unprivileged_mutating_masks_denied() {
        assert!(safe_mask(0x0012_00a9));
        for mask in [2, 4, 0x10, 0x100, 0x10000, 0x40000, 0x80000, 0x40000000] {
            assert!(!safe_mask(mask));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const ABC: ExpectedContent = ExpectedContent {
        bytes: 3,
        sha256: [
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
            0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
            0xf2, 0x00, 0x15, 0xad,
        ],
    };

    #[cfg(windows)]
    #[test]
    fn relative_executable_path_denied() {
        assert!(matches!(
            LockedExecutable::open(std::path::Path::new("worker.exe"), ABC),
            Err(VerifyError::InvalidExpectation)
        ));
    }

    #[cfg(windows)]
    #[test]
    fn ambiguous_executable_paths_denied() {
        for path in [
            r"C:\folder\..\worker.exe",
            r"C:\folder\worker.exe:stream",
            r"C:\folder\worker.exe.",
            r"\\server\share\worker.exe",
        ] {
            assert!(matches!(
                LockedExecutable::open(std::path::Path::new(path), ABC),
                Err(VerifyError::InvalidExpectation)
            ));
        }
    }

    #[test]
    fn known_sha256_vector() {
        assert_eq!(
            verify_reader(&mut Cursor::new(b"abc"), ABC),
            Ok(ContentMatch {
                bytes: 3,
                sha256: ABC.sha256
            })
        );
    }

    #[test]
    fn same_length_tamper_fails() {
        assert_eq!(
            verify_reader(&mut Cursor::new(b"abd"), ABC),
            Err(VerifyError::DigestMismatch)
        );
    }

    #[test]
    fn short_and_long_input_fail() {
        for input in [&b"ab"[..], &b"abcd"[..]] {
            assert_eq!(
                verify_reader(&mut Cursor::new(input), ABC),
                Err(VerifyError::SizeMismatch)
            );
        }
    }

    #[test]
    fn invalid_size_is_rejected_before_read() {
        let mut reader = Cursor::new(b"abc");
        let bad = ExpectedContent {
            bytes: MAX_EXECUTABLE_BYTES + 1,
            ..ABC
        };
        assert_eq!(
            verify_reader(&mut reader, bad),
            Err(VerifyError::InvalidExpectation)
        );
        assert_eq!(reader.position(), 0);
    }
}
