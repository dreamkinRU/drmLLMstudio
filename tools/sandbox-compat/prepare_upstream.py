"""Compile-only candidate source correction; never runs sandbox code.

Run only on the exact pinned clean source checkout in disposable CI.
No changes to system ACLs, profiles, or the upstream remote.
"""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent / "upstream"
PIN = "81e14e5567fab1b88236e0b89c6741e8aa5f8f58"


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args], text=True).strip()


assert git("rev-parse", "HEAD") == PIN
assert not git("status", "--porcelain")


def replace_exact(path, before, after):
    file = ROOT / path
    content = file.read_text(encoding="utf-8")
    if content.count(before) != 1:
        raise RuntimeError(f"source mismatch: {path}")
    file.write_text(content.replace(before, after), encoding="utf-8", newline="\n")


compile_path = "src/backend/appcontainer/compile.rs"
# Do not recursively modify Windows/Program Files baseline ACLs.
replace_exact(
    compile_path,
    "//! Explicit rules are applied recursively and fail closed. Baseline Windows\n//! roots needed to launch executables are granted read/execute best-effort;\n//! user policy is never flattened silently.",
    "//! Explicit roots only; no broad system ACL grants.\n//! Compile-only candidate; explicit grants still require transactional cleanup.",
)
replace_exact(compile_path, "    apply_baseline_readonly(profile);\n", "")
file = ROOT / compile_path
source = file.read_text(encoding="utf-8")
start = source.index('#[cfg(windows)]\nfn apply_baseline_readonly')
end = source.index('#[cfg(windows)]\nfn grant_recursive', start)
file.write_text(source[:start] + source[end:], encoding="utf-8", newline="\n")
replace_exact(
    compile_path,
    "    let metadata = std::fs::symlink_metadata(path).map_err(|err| err.to_string())?;",
    "    use std::os::windows::fs::MetadataExt;\n"
    "    let metadata = std::fs::symlink_metadata(path).map_err(|err| err.to_string())?;\n"
    "    // FILE_ATTRIBUTE_REPARSE_POINT: reject rather than traverse.\n"
    "    if metadata.file_attributes() & 0x400 != 0 {\n"
    '        return Err("reparse point in grant root".into());\n'
    "    }",
)
replace_exact(
    compile_path,
    """            if let Err(err) = grant_recursive(&entry_path, profile, access) {
                // Existing protected system files may reject explicit grants;
                // those paths are not user policy and are allowed to remain
                // inaccessible to the sandbox.
                let _ = err;
            }""",
    "            grant_recursive(&entry_path, profile, access)?;",
)
# Fixture-only, thread-local one-shot failure immediately after a real grant.
replace_exact(
    compile_path,
    '#[cfg(windows)]\nfn grant_recursive(',
    '#[cfg(all(windows, feature = "drm-native-fixture"))]\n'
    'std::thread_local! { static FAIL_AFTER_GRANT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }\n'
    '#[cfg(all(windows, feature = "drm-native-fixture"))]\n'
    'pub(super) fn arm_grant_fault() { FAIL_AFTER_GRANT.with(|flag| flag.set(true)); }\n'
    '#[cfg(windows)]\nfn grant_recursive(',
)
replace_exact(
    compile_path,
    '        .map_err(|err| err.to_string())?;\n\n    if metadata.is_dir() {',
    '        .map_err(|err| err.to_string())?;\n'
    '    #[cfg(feature = "drm-native-fixture")]\n'
    '    if FAIL_AFTER_GRANT.with(|flag| flag.replace(false)) {\n'
    '        return Err("R1 injected failure after real grant".into());\n'
    '    }\n\n    if metadata.is_dir() {',
)
replace_exact(
    "src/child.rs",
    """        if let Some(job) = &self.job {
            let _ = job.terminate();
            return Ok(());
        }""",
    """        if let Some(job) = &self.job {
            return job.terminate();
        }""",
)
# Use an aggregate job limit, not a per-process limit advertised as tree memory.
job = ROOT / "src/job.rs"
source = job.read_text(encoding="utf-8")
assert source.count("JOB_OBJECT_LIMIT_PROCESS_MEMORY") == 2
assert source.count("info.ProcessMemoryLimit = bytes as usize;") == 1
job.write_text(
    source.replace("JOB_OBJECT_LIMIT_PROCESS_MEMORY", "JOB_OBJECT_LIMIT_JOB_MEMORY")
    .replace("info.ProcessMemoryLimit = bytes as usize;", "info.JobMemoryLimit = bytes as usize;"),
    encoding="utf-8",
    newline="\n",
)

# Candidate only: verify effective AppContainer identity and owned Job before resume;
# distinguish root exit from full Job quiescence. Never invoke these APIs in CI.
replace_exact("src/backend/appcontainer/spawn.rs",
    "        let env_diag = env_block\n            .map(|block| {\n                let first: Vec<String> = block\n                    .split(|unit| *unit == 0)\n                    .take(6)\n                    .map(|part| String::from_utf16_lossy(part))\n                    .collect();\n                format!(\"env_len={} first={first:?}\", block.len())\n            })\n            .unwrap_or_else(|| \"env=none\".into());\n",
    "",
)
replace_exact("src/backend/appcontainer/spawn.rs",
    "message: format!(\"CreateProcessW failed: {error} ({env_diag})\"),",
    "message: format!(\"CreateProcessW failed: {error}\"),",
)
replace_exact("src/backend/appcontainer/spawn.rs",
    "    // SAFETY: `hThread` is the just-created main thread handle; ResumeThread",
    "    // Do not resume a process until the effective token and exact owned job\n    // are independently verified. A query failure is a denial, never a fallback.\n    if let Err(err) = verify_suspended_token(process_information.hProcess, caps.capabilities.AppContainerSid)\n        .and_then(|_| job.verify_member(process_information.hProcess))\n    {\n        let _ = job.terminate();\n        terminate_and_reap(process_information.hProcess, process_information.hThread);\n        return Err(err);\n    }\n    // SAFETY: `hThread` is the just-created main thread handle; ResumeThread",
)
replace_exact("src/backend/appcontainer/spawn.rs",
    "    if resumed == u32::MAX {",
    "    if resumed != 1 {",
)
replace_exact("src/backend/appcontainer/spawn.rs",
    "message: format!(\"ResumeThread failed: {error}\"),",
    "message: format!(\"unexpected ResumeThread count: {resumed}, Win32 error: {error}\"),",
)
replace_exact("src/backend/appcontainer/spawn.rs",
    "fn delete_attribute_list(attribute_list: LPPROC_THREAD_ATTRIBUTE_LIST) {",
    "// This checks the actual token on the suspended process, not requested launch attributes.\nfn verify_suspended_token(process: HANDLE, expected_sid: PSID) -> Result<(), SandboxError> {\n    use std::os::windows::io::OwnedHandle;\n    use windows_sys::Win32::Security::{\n        EqualSid, IsValidSid, TokenAppContainerSid, TokenCapabilities, TokenIsAppContainer,\n        TOKEN_APPCONTAINER_INFORMATION, TOKEN_INFORMATION_CLASS,\n    };\n    let denied = || SandboxError::PolicyCompileFailed {\n        backend: BackendKind::AppContainer,\n        reason: \"suspended process token verification failed\".into(),\n    };\n    let mut token: HANDLE = std::ptr::null_mut();\n    // SAFETY: process is an owned live process handle; out pointer is initialized.\n    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 || token.is_null() {\n        return Err(denied());\n    }\n    // SAFETY: successful OpenProcessToken transfers ownership of this handle.\n    let token = unsafe { OwnedHandle::from_raw_handle(token) };\n    // Query a bounded, pointer-aligned buffer; the OS owns returned pointer layout.\n    let query = |class: TOKEN_INFORMATION_CLASS| -> Result<(Vec<usize>, usize), SandboxError> {\n        let mut size = 0u32;\n        // SAFETY: size query with null buffer and valid out pointer.\n        unsafe { GetTokenInformation(token.as_raw_handle(), class, std::ptr::null_mut(), 0, &mut size) };\n        if size == 0 || size > 65536 { return Err(denied()); }\n        let mut data = vec![0usize; (size as usize).div_ceil(std::mem::size_of::<usize>())];\n        let mut returned = 0u32;\n        // SAFETY: buffer is aligned and at least size bytes; token is owned and live.\n        if unsafe { GetTokenInformation(token.as_raw_handle(), class, data.as_mut_ptr().cast(), size, &mut returned) } == 0\n            || returned == 0 || returned > size {\n            return Err(denied());\n        }\n        Ok((data, returned as usize))\n    };\n    let (flag, len) = query(TokenIsAppContainer)?;\n    if len != std::mem::size_of::<u32>() || unsafe { *flag.as_ptr().cast::<u32>() } != 1 {\n        return Err(denied());\n    }\n    let (sid_data, len) = query(TokenAppContainerSid)?;\n    if len < std::mem::size_of::<TOKEN_APPCONTAINER_INFORMATION>() {\n        return Err(denied());\n    }\n    // SAFETY: OS filled an aligned TOKEN_APPCONTAINER_INFORMATION with a SID\n    // that remains valid while the query buffer is alive.\n    let actual = unsafe { (*sid_data.as_ptr().cast::<TOKEN_APPCONTAINER_INFORMATION>()).TokenAppContainer };\n    if actual.is_null() || expected_sid.is_null() ||\n        unsafe { IsValidSid(actual) == 0 || IsValidSid(expected_sid) == 0 || EqualSid(actual, expected_sid) == 0 } {\n        return Err(denied());\n    }\n    let (groups, len) = query(TokenCapabilities)?;\n    // TOKEN_GROUPS starts with a DWORD GroupCount. This policy allows zero capabilities.\n    if len < std::mem::size_of::<u32>() || unsafe { *groups.as_ptr().cast::<u32>() } != 0 {\n        return Err(denied());\n    }\n    Ok(())\n}\n\nfn delete_attribute_list(attribute_list: LPPROC_THREAD_ATTRIBUTE_LIST) {",
)
replace_exact("src/job.rs",
    "    /// Terminate every process currently contained in the job.",
    "    /// Verify membership in this exact owned job, rather than any enclosing job.\n    pub(crate) fn verify_member(&self, process: HANDLE) -> Result<(), SandboxError> {\n        use windows_sys::Win32::System::JobObjects::IsProcessInJob;\n        let mut member = 0;\n        // SAFETY: live owned job and process handles, valid BOOL out pointer.\n        if unsafe { IsProcessInJob(process, self.handle, &mut member) } == 0 {\n            return Err(SandboxError::Io(io::Error::last_os_error()));\n        }\n        if member == 0 {\n            return Err(SandboxError::Io(io::Error::new(io::ErrorKind::PermissionDenied, \"process not in owned job\")));\n        }\n        Ok(())\n    }\n\n    pub(crate) fn active_processes(&self) -> Result<u32, SandboxError> {\n        use windows_sys::Win32::System::JobObjects::{\n            QueryInformationJobObject, JobObjectBasicAccountingInformation, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,\n        };\n        let mut accounting: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };\n        // SAFETY: exact information class and correctly sized initialized output.\n        if unsafe { QueryInformationJobObject(self.handle, JobObjectBasicAccountingInformation,\n            (&mut accounting as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),\n            std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32, std::ptr::null_mut()) } == 0 {\n            return Err(SandboxError::Io(io::Error::last_os_error()));\n        }\n        Ok(accounting.ActiveProcesses)\n    }\n\n    /// Terminate every process currently contained in the job.",
)
replace_exact("src/child.rs",
    "    /// Wait for completion, applying the configured timeout when present.",
    "    /// Poll the entire owned Job. Root exit alone is insufficient.\n    pub fn try_wait_scope(&mut self) -> Result<Option<std::process::ExitStatus>, SandboxError> {\n        #[cfg(windows)]\n        {\n            let Some(status) = self.try_wait()? else { return Ok(None); };\n            let job = self.job.as_ref().ok_or(no_child())?;\n            if job.active_processes()? == 0 { Ok(Some(status)) } else { Ok(None) }\n        }\n        #[cfg(not(windows))]\n        { Err(SandboxError::UnsupportedPlatform) }\n    }\n\n    /// Wait for completion, applying the configured timeout when present.",
)

print(git("diff", "--check"))
print(git("diff", "--stat"))
print(git("diff"))
