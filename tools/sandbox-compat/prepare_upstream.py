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
print(git("diff", "--check"))
print(git("diff", "--stat"))
print(git("diff"))
