"""Add a CI-only fixed AppContainer canary to the already patched pinned checkout.

No arbitrary program/path API; no changes to upstream remote or system ACLs.
This is engineering evidence only, not a production sandbox.
"""
import os
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE / "upstream"
PIN = "81e14e5567fab1b88236e0b89c6741e8aa5f8f58"
if os.environ.get("GITHUB_ACTIONS") != "true":
    raise RuntimeError("native fixture preparation is CI-only")
assert subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip() == PIN

def replace_exact(path, before, after):
    file = ROOT / path
    content = file.read_text(encoding="utf-8")
    if content.count(before) != 1:
        raise RuntimeError(f"source mismatch: {path}")
    file.write_text(content.replace(before, after), encoding="utf-8", newline="\n")

# The original automatic probe may recursively copy its host or use an
# environment-selected helper. Disable it completely in this test build.
probe = ROOT / "src/backend/appcontainer/probe.rs"
original = subprocess.check_output(["git", "-C", str(ROOT), "show", "HEAD:src/backend/appcontainer/probe.rs"], text=True)
assert probe.read_text(encoding="utf-8") == original
probe.write_text('pub(crate) fn launch_probe() -> Result<(), String> {\n    Err("automatic probe disabled in DRM native fixture build".into())\n}\n', encoding="utf-8", newline="\n")

# Narrow writable ACEs to generic file read/write/execute, not WRITE_DAC/owner.
replace_exact("src/backend/appcontainer/compile.rs",
    "const FILE_ALL_ACCESS: u32 = 0x001F_01FF;",
    "const FILE_ALL_ACCESS: u32 = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE | 0x0012_0116;")

# Failed spawn must not wait forever in this disposable fixture executable.
replace_exact("src/backend/appcontainer/spawn.rs",
    "        let _ = windows_sys::Win32::System::Threading::WaitForSingleObject(process, u32::MAX);",
    "        if windows_sys::Win32::System::Threading::WaitForSingleObject(process, 5000) != windows_sys::Win32::Foundation::WAIT_OBJECT_0 {\n"
    "            eprintln!(\"fixture failed-spawn cleanup unresolved\");\n"
    "            std::process::abort();\n"
    "        }")

manifest = ROOT / "Cargo.toml"
source = manifest.read_text(encoding="utf-8")
assert "[features]" not in source
manifest.write_text(source + "\n[features]\ndrm-native-fixture = []\n", encoding="utf-8", newline="\n")
module = ROOT / "src/backend/appcontainer/mod.rs"
source = module.read_text(encoding="utf-8")
module.write_text(source + "\n#[cfg(all(windows, feature = \"drm-native-fixture\"))]\npub(crate) mod drm_fixture;\n", encoding="utf-8", newline="\n")
(ROOT / "src/backend/appcontainer/drm_fixture.rs").write_text(
    (HERE / "native_fixture.rs").read_text(encoding="utf-8"), encoding="utf-8", newline="\n")
lib = ROOT / "src/lib.rs"
source = lib.read_text(encoding="utf-8")
lib.write_text(source + '\n#[cfg(all(windows, feature = "drm-native-fixture"))]\npub fn drm_native_fixture() -> Result<(), String> {\n    backend::appcontainer::drm_fixture::run()\n}\n#[cfg(all(windows, feature = "drm-native-fixture"))]\npub fn drm_reference_fixture() -> Result<(), String> {\n    backend::appcontainer::drm_fixture::run_reference()\n}\n', encoding="utf-8", newline="\n")
subprocess.run(["git", "-C", str(ROOT), "diff", "--check"], check=True)

# Compile the independent launcher candidate against the same pinned backend.
# No fixture entry point calls it; no production readiness is asserted.
module = ROOT / "src/backend/appcontainer/mod.rs"
with module.open("a", encoding="utf-8") as out:
    out.write('\n#[cfg(windows)]\nmod drm_production_launcher;\n')
(ROOT / "src/backend/appcontainer/drm_production_launcher.rs").write_text(
    (HERE / "production_launcher.rs").read_text(encoding="utf-8"), encoding="utf-8", newline="\n")
subprocess.run(["git", "-C", str(ROOT), "diff", "--check"], check=True)

# Link the shared gated protocol implementation into the pinned backend.
with manifest.open("a", encoding="utf-8") as out:
    out.write('\n[dependencies.drm-llm]\npath = "../../../crates/drm-llm"\n')
