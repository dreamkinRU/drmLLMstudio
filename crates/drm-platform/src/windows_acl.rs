//! Narrow Windows security descriptor adapter; no execution authority.
use super::VerifyError;
use std::ffi::c_void;
use std::fs::File;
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
    fn IsValidSid(sid: *mut c_void) -> i32;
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
    !sid.is_null()
        && unsafe {
            IsValidSid(sid) != 0 && (IsWellKnownSid(sid, 22) != 0 || IsWellKnownSid(sid, 26) != 0)
        }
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
            let sid_count = bytes.add(9).read();
            if 16 + u16::from(sid_count) * 4 > size {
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
