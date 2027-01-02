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
    matches = re.findall(pattern, source, re.DOTALL)
    if not matches:
        raise AssertionError(f"Unable to parse command list: {pattern}")
    names: list[str] = []
    for match in matches:
        names.extend(re.findall(r"[a-z][a-z0-9_]*", match))
    return list(dict.fromkeys(names))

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
# The custom capability does not enable core:default. Grant only event
# listener cleanup and the four window commands used by the custom titlebar.
# Do not grant frontend emit/emit-to or broad core window/event defaults.
window_permissions = {
    "core:window:allow-close",
    "core:window:allow-minimize",
    "core:window:allow-toggle-maximize",
    "core:window:allow-start-dragging",
}
expected = {"allow-" + name.replace("_", "-") for name in handlers} | window_permissions | {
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

# Custom titlebar commands need explicit ACL permissions; browser fixtures do
# not exercise Tauri permission enforcement. Keep this static guard cheap and
# leave actual Windows/WebView interaction as a separate acceptance gate.
window_controls = (ROOT / "apps" / "desktop" / "src" / "adapters" / "window-controls.ts").read_text(encoding="utf-8")
for method in ("minimize", "toggleMaximize", "close"):
    assert f"getCurrentWindow().{method}()" in window_controls, f"Missing window adapter call: {method}"
studio_app = (ROOT / "apps" / "desktop" / "src" / "StudioApp.tsx").read_text(encoding="utf-8")
assert 'className="topbar" data-tauri-drag-region' in studio_app, "Topbar drag region missing"
assert studio_app.count("data-tauri-drag-region") >= 6, (
    "Drag region must cover the topbar and its non-interactive children; "
    "Tauri applies the attribute only to the direct element"
)
print("PASS static custom titlebar ACL and non-interactive drag regions")

# Local GUI worker must not allocate a visible Windows console. This is a
# cheap source guard, not a substitute for interactive Windows acceptance.
resident = (TAURI / "src" / "resident_worker.rs").read_text(encoding="utf-8")
launch = re.search(r"let child = Command::new\(worker\)(.*?)\.spawn\(\)", resident, re.DOTALL)
assert launch and ".creation_flags(0x0800_0000)" in launch.group(1), "Resident worker must use CREATE_NO_WINDOW"
for pipe in (".stdin(Stdio::piped())", ".stdout(Stdio::piped())", ".stderr(Stdio::from(load_log))"):
    assert pipe in launch.group(1), f"Resident worker must preserve {pipe}"
print("PASS static resident worker no-console and stdio contract")
