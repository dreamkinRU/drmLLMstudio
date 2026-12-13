//! Current-process account identity, not process isolation or database integrity.
use super::{PrincipalError, ProcessPrincipal};
use std::mem::{size_of, size_of_val};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER},
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

struct OwnedToken(HANDLE);
impl Drop for OwnedToken {
    fn drop(&mut self) {
        // SAFETY: this handle was returned by successful OpenProcessToken.
        // The borrowed pseudo process handle is never stored here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn parse_sid(bytes: &[u8]) -> Result<ProcessPrincipal, PrincipalError> {
    let invalid = PrincipalError::InvalidToken;
    if bytes.len() < 8 || bytes[0] != 1 || bytes[1] > 15 {
        return Err(invalid);
    }
    let count = usize::from(bytes[1]);
    let len = 8 + count * 4;
    let sid = bytes.get(..len).ok_or(invalid)?;
    let authority = sid[2..8].iter().fold(0u64, |a, b| (a << 8) | u64::from(*b));
    // Canonical Windows SID string: large authorities use 12 hex digits.
    let mut canonical = if authority > u64::from(u32::MAX) {
        format!("S-1-0x{authority:012x}")
    } else {
        format!("S-1-{authority}")
    };
    for part in sid[8..].chunks_exact(4) {
        let value = u32::from_le_bytes(part.try_into().map_err(|_| invalid)?);
        canonical.push_str(&format!("-{value}"));
    }
    Ok(ProcessPrincipal(canonical))
}

fn bounded_sid(bytes: &[u8], address: usize) -> Result<ProcessPrincipal, PrincipalError> {
    let offset = address.checked_sub(bytes.as_ptr() as usize)
        .ok_or(PrincipalError::InvalidToken)?;
    if offset < size_of::<TOKEN_USER>() {
        return Err(PrincipalError::InvalidToken);
    }
    parse_sid(bytes.get(offset..).ok_or(PrincipalError::InvalidToken)?)
}

fn acquire_token() -> Result<OwnedToken, PrincipalError> {
    let mut handle = HANDLE::default();
    // SAFETY: valid output pointer; pseudo handle is borrowed, TOKEN_QUERY only.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) }
        .map_err(|_| PrincipalError::Unavailable)?;
    Ok(OwnedToken(handle))
}

fn with_token<T>(
    acquire: impl FnOnce() -> Result<T, PrincipalError>,
    query: impl FnOnce(&T) -> Result<ProcessPrincipal, PrincipalError>,
) -> Result<ProcessPrincipal, PrincipalError> {
    let token = acquire()?;
    query(&token)
}

pub(super) fn current() -> Result<ProcessPrincipal, PrincipalError> {
    with_token(acquire_token, query_token)
}

fn query_token(token: &OwnedToken) -> Result<ProcessPrincipal, PrincipalError> {
    // Fixed bounded, pointer-aligned, zero-initialized storage. No heap SID
    // conversion or LocalFree is needed: canonical formatting uses validated bytes.
    let mut words = [0usize; 128];
    let capacity = size_of_val(&words);
    let mut returned = 0u32;
    // SAFETY: writable buffer of capacity bytes, valid owned token and length output.
    unsafe {
        GetTokenInformation(token.0, TokenUser, Some(words.as_mut_ptr().cast()),
            capacity as u32, &mut returned)
    }.map_err(|_| PrincipalError::Unavailable)?;
    let len = returned as usize;
    validate_length(len, capacity)?;
    // SAFETY: buffer is initialized, aligned for TOKEN_USER (pointer alignment),
    // and returned length covers the header. Read only the raw SID pointer value.
    let address = unsafe { (*words.as_ptr().cast::<TOKEN_USER>()).User.Sid.0 as usize };
    // SAFETY: initialized backing array remains alive; len checked above.
    let bytes = unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), len) };
    // Never dereference the returned pointer; use checked offset into our buffer.
    bounded_sid(bytes, address)
}

fn validate_length(len: usize, capacity: usize) -> Result<(), PrincipalError> {
    if len < size_of::<TOKEN_USER>() || len > capacity {
        return Err(PrincipalError::InvalidToken);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_and_truncated_sid() {
        for bytes in [&[][..], &[2, 0, 0, 0, 0, 0, 0, 0], &[1, 16, 0, 0, 0, 0, 0, 0],
            &[1, 1, 0, 0, 0, 0, 0, 0]] {
            assert!(parse_sid(bytes).is_err());
        }
    }
    #[test]
    fn rejects_outside_pointer() {
        let bytes = [0u8; 64];
        assert!(bounded_sid(&bytes, 0).is_err());
        assert!(bounded_sid(&bytes, bytes.as_ptr() as usize).is_err());
        assert!(bounded_sid(&bytes, bytes.as_ptr() as usize + bytes.len()).is_err());
    }
    #[test]
    fn synthetic_sid_canonical() {
        let bytes = [1, 1, 0, 0, 0, 0, 0, 42, 7, 0, 0, 0];
        assert!(parse_sid(&bytes).unwrap().as_str() == "S-1-42-7");
    }
    #[test]
    fn authority_boundaries() {
        for (authority, expected) in [
            ([0, 0, 255, 255, 255, 255], "S-1-4294967295-7"),
            ([0, 1, 0, 0, 0, 0], "S-1-0x000100000000-7"),
            ([255; 6], "S-1-0xffffffffffff-7"),
        ] {
            let mut bytes = [1, 1, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0];
            bytes[2..8].copy_from_slice(&authority);
            assert!(parse_sid(&bytes).unwrap().as_str() == expected);
        }
    }

    #[test]
    fn acquisition_failure_skips_query() {
        let result = with_token::<()>(
            || Err(PrincipalError::Unavailable),
            |_| panic!("query must not run"),
        );
        assert!(matches!(result, Err(PrincipalError::Unavailable)));
    }

    #[test]
    fn query_failure_drops_token() {
        struct Probe<'a>(&'a std::cell::Cell<bool>);
        impl Drop for Probe<'_> {
            fn drop(&mut self) {
                self.0.set(true);
            }
        }
        let dropped = std::cell::Cell::new(false);
        let result = with_token(
            || Ok(Probe(&dropped)),
            |_| Err(PrincipalError::Unavailable),
        );
        assert!(matches!(result, Err(PrincipalError::Unavailable)));
        assert!(dropped.get());
    }

    #[test]
    fn returned_length_bounds() {
        let header = size_of::<TOKEN_USER>();
        assert!(validate_length(header - 1, 1024).is_err());
        assert!(validate_length(header, 1024).is_ok());
        assert!(validate_length(1024, 1024).is_ok());
        assert!(validate_length(1025, 1024).is_err());
    }

    #[test]
    fn repeated_identity_consistent() {
        let a = current().unwrap();
        let b = current().unwrap();
        assert!(a == b);
    }
}
