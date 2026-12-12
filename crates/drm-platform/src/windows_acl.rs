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
    fn GetSecurityDescriptorLength(descriptor: *mut c_void) -> u32;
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

// The OS supplies a self-relative security descriptor. An embedded owner SID
// or DACL must be entirely inside the descriptor before any raw reads.
fn inside_descriptor(base: usize, total: usize, pointer: usize, length: usize) -> bool {
    if base.checked_add(total).is_none() {
        return false;
    }
    pointer.checked_sub(base).is_some_and(|offset| {
        offset >= 20 && offset.checked_add(length).is_some_and(|end| end <= total)
    })
}

/// Parse only basic access-allowed/denied ACEs. Reject padding, truncation,
/// unsupported formats and SID lengths before passing a pointer to Windows.
fn basic_ace(ace: &[u8]) -> Result<(u8, u32, &[u8]), VerifyError> {
    if ace.len() < 16 || !matches!(ace[0], 0 | 1) {
        return Err(VerifyError::UntrustedAcl);
    }
    let size = usize::from(u16::from_le_bytes([ace[2], ace[3]]));
    // ACE size = eight-byte ACE header + eight-byte SID header + four
    // bytes per subauthority; the count is u8 and cannot overflow usize.
    let expected_len = 16 + usize::from(ace[9]) * 4;
    if size != ace.len() || expected_len != size || ace[8] != 1 {
        return Err(VerifyError::UntrustedAcl);
    }
    let mask = u32::from_le_bytes([ace[4], ace[5], ace[6], ace[7]]);
    Ok((ace[0], mask, &ace[8..]))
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
    if status != 0 || descriptor.is_null() || owner.is_null() || dacl.is_null() {
        return Err(VerifyError::UntrustedAcl);
    }
    // SAFETY: GetSecurityInfo produced an allocated descriptor; its length is
    // queried before reading any embedded SID or ACL header.
    let descriptor_size = unsafe { GetSecurityDescriptorLength(descriptor) } as usize;
    let base = descriptor as usize;
    if descriptor_size < 20
        || !inside_descriptor(base, descriptor_size, owner as usize, 8)
        || !inside_descriptor(base, descriptor_size, dacl as usize, 8)
    {
        return Err(VerifyError::UntrustedAcl);
    }
    // SAFETY: the SID header and ACL header are within the descriptor above.
    unsafe {
        let subauthorities = usize::from(owner.cast::<u8>().add(1).read());
        let owner_size = 8 + subauthorities * 4;
        if !inside_descriptor(base, descriptor_size, owner as usize, owner_size)
            || !privileged(owner)
        {
            return Err(VerifyError::UntrustedAcl);
        }
        let header = dacl.cast::<u8>();
        let acl_size = usize::from(header.add(2).cast::<u16>().read_unaligned());
        let count = header.add(4).cast::<u16>().read_unaligned();
        if acl_size < 8
            || !inside_descriptor(base, descriptor_size, dacl as usize, acl_size)
            || IsValidAcl(dacl) == 0
        {
            return Err(VerifyError::UntrustedAcl);
        }
        let start = header as usize;
        for index in 0..u32::from(count) {
            let mut ace = ptr::null_mut();
            if GetAce(dacl, index, &mut ace) == 0 || ace.is_null() {
                return Err(VerifyError::UntrustedAcl);
            }
            // GetAce and IsValidAcl establish that the ACE lives in this ACL.
            // Verify its extent before constructing a slice or calling SID FFI.
            let bytes = ace.cast::<u8>();
            let offset = (bytes as usize)
                .checked_sub(start)
                .ok_or(VerifyError::UntrustedAcl)?;
            if offset < 8 || offset.checked_add(4).is_none_or(|end| end > acl_size) {
                return Err(VerifyError::UntrustedAcl);
            }
            let size = usize::from(bytes.add(2).cast::<u16>().read_unaligned());
            if size < 16 || offset.checked_add(size).is_none_or(|end| end > acl_size) {
                return Err(VerifyError::UntrustedAcl);
            }
            let (kind, mask, sid) = basic_ace(std::slice::from_raw_parts(bytes, size))?;
            let sid_ptr = sid.as_ptr().cast_mut().cast::<c_void>();
            if IsValidSid(sid_ptr) == 0 {
                return Err(VerifyError::UntrustedAcl);
            }
            if kind == 0 && !safe_mask(mask) && !privileged(sid_ptr) {
                return Err(VerifyError::UntrustedAcl);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn well_known_sid_owner_allowlist_is_exact() {
    // S-1-5-18 (SYSTEM) and S-1-5-32-544 (Administrators).
    let mut system = [1u8, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];
    let mut administrators = [1u8, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 32, 2, 0, 0];
    // S-1-1-0 (Everyone) must not be accepted as a privileged owner.
    let mut everyone = [1u8, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
    assert!(privileged(system.as_mut_ptr().cast()));
    assert!(privileged(administrators.as_mut_ptr().cast()));
    assert!(!privileged(everyone.as_mut_ptr().cast()));
}

#[cfg(test)]
#[test]
fn unprivileged_mutating_masks_denied() {
    assert!(safe_mask(0x0012_00a9));
    for mask in [2, 4, 0x10, 0x100, 0x10000, 0x40000, 0x80000, 0x40000000] {
        assert!(!safe_mask(mask));
    }
}

#[cfg(test)]
#[test]
fn descriptor_ranges_reject_overflow_and_out_of_bounds() {
    assert!(inside_descriptor(100, 64, 120, 8));
    assert!(!inside_descriptor(100, 64, 119, 8));
    assert!(!inside_descriptor(100, 64, 160, 8));
    assert!(!inside_descriptor(100, 64, 80, 8));
    assert!(!inside_descriptor(usize::MAX - 32, 64, usize::MAX - 4, 8));
}

#[cfg(test)]
#[test]
fn basic_ace_rejects_truncated_overlong_and_unsupported_sid() {
    // ACCESS_ALLOWED_ACE: S-1-1-0 (Everyone), READ_DATA.
    let valid: [u8; 20] = [0, 0, 20, 0, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
    assert_eq!(
        basic_ace(&valid).map(|(kind, mask, sid)| (kind, mask, sid.len())),
        Ok((0, 1, 12))
    );
    assert_eq!(basic_ace(&valid[..19]), Err(VerifyError::UntrustedAcl));
    let mut invalid = valid;
    invalid[0] = 5; // object-specific ACE is not in the allowlist
    assert_eq!(basic_ace(&invalid), Err(VerifyError::UntrustedAcl));
    invalid = valid;
    invalid[2] = 0xff; // ACE size extends past its allocated region
    assert_eq!(basic_ace(&invalid), Err(VerifyError::UntrustedAcl));
    invalid = valid;
    invalid[9] = 15; // SID subauthority count exceeds ACE extent
    assert_eq!(basic_ace(&invalid), Err(VerifyError::UntrustedAcl));
    invalid = valid;
    invalid[8] = 0; // invalid SID revision
    assert_eq!(basic_ace(&invalid), Err(VerifyError::UntrustedAcl));
}
