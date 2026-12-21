"""Reject missing Tauri IPC registrations before expensive Windows native builds.

Static consistency check only; desktop compilation and runtime acceptance are separate.
"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TAURI = ROOT / "apps" / "desktop" / "src-tauri"
SOURCE = (TAURI / "src" / "main.rs").read_text(encoding="utf-8")
BUILD = (TAURI / "build.rs").read_text(encoding="utf-8")
CAP = json.loads((TAURI / "capabilities" / "diagnostics.json").read_text(encoding="utf-8"))
FRONTEND = (ROOT / "apps" / "desktop" / "src" / "hooks" / "useChat.ts").read_text(encoding="utf-8")
INFERENCE = (ROOT / "apps" / "desktop" / "src" / "adapters" / "local-inference.ts").read_text(encoding="utf-8")

def command_names(source: str, pattern: str) -> list[str]:
    match = re.search(pattern, source, re.DOTALL)
    if not match:
        raise AssertionError(f"Unable to parse command list: {pattern}")
    return re.findall(r"[a-z][a-z0-9_]*", match.group(1))

handlers = command_names(SOURCE, r"tauri::generate_handler!\[(.*?)\]")
manifest = re.search(r"AppManifest::new\(\)\.commands\(&\[(.*?)\]\)", BUILD, re.DOTALL)
assert manifest, "Tauri AppManifest command registration missing"
registered = re.findall(r'"([a-z][a-z0-9_]*)"', manifest.group(1))
assert len(handlers) == len(set(handlers)), "Duplicate Tauri handler"
assert len(registered) == len(set(registered)), "Duplicate AppManifest command"
assert set(registered) == set(handlers), (
    f"Mismatch: manifest missing {set(handlers)-set(registered)}, "
    f"unhandled {set(registered)-set(handlers)}"
)
permissions = CAP["permissions"]
assert CAP["windows"] == ["main"], "Unexpected window permission scope"
assert len(permissions) == len(set(permissions)), "Duplicate desktop capability"
# The custom capability does not enable core:default. Tauri event listener
# registration and cleanup are the only core permissions needed by the chat.
# Do not grant frontend emit/emit-to or the broad core event default.
expected = {"allow-" + name.replace("_", "-") for name in handlers} | {
    "core:event:allow-listen", "core:event:allow-unlisten"
}
assert set(permissions) == expected, (
    f"Capabilities missing {expected-set(permissions)}, "
    f"unexpected {set(permissions)-expected}"
)
assert 'invoke<InferenceSettings>("configure_local_inference"' in INFERENCE, (
    "Frontend must configure inference through the scoped Tauri command"
)
assert 'invoke<CancelGenerationParams>("generate_local"' in INFERENCE, (
    "Frontend generation command changed without updating this guard"
)
stream = (ROOT / "apps" / "desktop" / "src" / "localStream.ts").read_text(encoding="utf-8")
assert "connectLocalStream({" in FRONTEND
for event in ("local-generation-delta", "local-generation-metrics", "local-generation-terminal"):
    assert event in stream, f"Missing event subscription: {event}"
print(f"PASS static Tauri IPC contract: {len(handlers)} scoped commands + listen/unlisten")

# Local GUI worker must not allocate a visible Windows console. This is a
# cheap source guard, not a substitute for interactive Windows acceptance.
resident = (TAURI / "src" / "resident_worker.rs").read_text(encoding="utf-8")
launch = re.search(r"let child = Command::new\(worker\)(.*?)\.spawn\(\)", resident, re.DOTALL)
assert launch and ".creation_flags(0x0800_0000)" in launch.group(1), "Resident worker must use CREATE_NO_WINDOW"
for pipe in (".stdin(Stdio::piped())", ".stdout(Stdio::piped())", ".stderr(Stdio::from(load_log))"):
    assert pipe in launch.group(1), f"Resident worker must preserve {pipe}"
print("PASS static resident worker no-console and stdio contract")
