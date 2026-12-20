"""Read-only SHA256 verification of a Portable artifact manifest.

Checks manifest entries against the actual artifact composition (EXE,
worker, README, dist files): relative safe paths only, no path traversal,
no missing files, hash must match. Never loads or uploads private GGUF
models. Native Windows/WebView2/Vulkan runs are NOT verified here.
"""
import argparse
import hashlib
import json
import re
from pathlib import Path, PurePosixPath

_SHA = re.compile(r"[0-9a-f]{64}")


def _safe_relpath(path):
    if not isinstance(path, str) or not path:
        return False
    p = PurePosixPath(path)
    return (not p.is_absolute() and ".." not in p.parts and "\\" not in path
            and str(p) == path and not path.startswith("/"))


def load_manifest(path):
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    if not isinstance(data, dict) or not isinstance(data.get("files"), list):
        raise ValueError("manifest must contain a files list")
    return data


def verify_manifest(root, manifest):
    """Return a list of (path, reason) problems; empty means PASS."""
    problems = []
    root = Path(root)
    seen = set()
    for entry in manifest["files"]:
        if not isinstance(entry, dict):
            problems.append(("<manifest>", "invalid entry"))
            continue
        path, sha = entry.get("path"), entry.get("sha256")
        if not _safe_relpath(path):
            problems.append((str(path), "unsafe path"))
            continue
        if path in seen:
            problems.append((path, "duplicate entry"))
            continue
        seen.add(path)
        if not isinstance(sha, str) or not _SHA.fullmatch(sha):
            problems.append((path, "invalid sha256"))
            continue
        target = root / path
        if not target.is_file():
            problems.append((path, "missing file"))
            continue
        digest = hashlib.sha256(target.read_bytes()).hexdigest()
        if digest != sha.lower():
            problems.append((path, f"hash mismatch {digest}"))
    return problems


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="extracted Portable artifact directory")
    parser.add_argument("manifest", type=Path, help="manifest JSON with files[] entries")
    args = parser.parse_args(argv)
    try:
        problems = verify_manifest(args.root, load_manifest(args.manifest))
    except (OSError, UnicodeError, ValueError, json.JSONDecodeError) as error:
        print(f"{args.manifest}: {error}")
        return 1
    for path, reason in problems:
        print(f"{path}: {reason}")
    if problems:
        return 1
    print(f"{args.root}: manifest PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
