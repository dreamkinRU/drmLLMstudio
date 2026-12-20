"""Restore original source mtimes only for an exact, content-verified cache."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

manifest = Path("target/drm-core-source-times.json")
files = [Path(os.fsdecode(p)) for p in subprocess.check_output(
    ["git", "ls-files", "-z", "--", "crates", "Cargo.toml", "Cargo.lock", ".cargo"]
).split(b"\0") if p]
def snapshot():
    return {p.as_posix(): {"sha256": hashlib.sha256(p.read_bytes()).hexdigest(),
                          "mtime_ns": p.stat().st_mtime_ns} for p in files}
if sys.argv[1] == "save":
    manifest.parent.mkdir(parents=True, exist_ok=True)
    manifest.write_text(json.dumps(snapshot()), encoding="utf-8")
elif sys.argv[1] == "restore":
    if not manifest.is_file():
        print("No source timestamp manifest; Cargo validates normally.")
        sys.exit(0)
    old = json.loads(manifest.read_text(encoding="utf-8"))
    current = snapshot()
    if old.keys() != current.keys() or any(
        old[k]["sha256"] != current[k]["sha256"] for k in current
    ):
        print("Source content mismatch; Cargo validates normally.")
        sys.exit(0)
    for k in current:
        p = Path(k)
        os.utime(p, ns=(p.stat().st_atime_ns, old[k]["mtime_ns"]))
    print(f"Restored original timestamps for {len(current)} content-verified files.")
else:
    raise SystemExit("Expected save or restore")
