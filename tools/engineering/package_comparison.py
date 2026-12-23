"""Measure independent file delivery; does not establish runtime ABI compatibility."""
import argparse
import hashlib
import json
from pathlib import Path

def inventory(root):
    root = Path(root)
    if not root.is_dir():
        raise ValueError("package directory missing")
    result = {}
    for p in sorted(root.rglob("*")):
        if p.is_symlink():
            raise ValueError("symlink in package")
        if p.is_file():
            name = p.relative_to(root).as_posix()
            key = name.casefold()
            if key in result:
                raise ValueError("case-insensitive package collision")
            with p.open("rb") as stream:
                digest = hashlib.file_digest(stream, "sha256").hexdigest()
            result[key] = {"path": name, "bytes": p.stat().st_size, "sha256": digest}
    return result

def compare(old, new):
    before, after = inventory(old), inventory(new)
    changed = [v for k, v in after.items() if k not in before or before[k]["sha256"] != v["sha256"]]
    return {"status": "DELIVERY_ESTIMATE_ONLY", "before_bytes": sum(v["bytes"] for v in before.values()),
            "after_bytes": sum(v["bytes"] for v in after.values()),
            "download_bytes": sum(v["bytes"] for v in changed), "changed": changed,
            "removed": [v["path"] for k, v in before.items() if k not in after]}

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("old", type=Path)
    p.add_argument("new", type=Path)
    args = p.parse_args()
    print(json.dumps(compare(args.old, args.new), indent=2))
