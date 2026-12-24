"""Compute local PE dependency closure from dumpbin /DEPENDENTS reports.
Dynamic loads are not represented: callers must explicitly retain their roots.
Never modifies the input package.
"""
import argparse
import json
import re
from pathlib import Path
import shutil

def closure(package, evidence, roots):
    files = {p.name.lower(): p for p in package.iterdir() if p.is_file()}
    pending = [name.lower() for name in roots]
    retained = set()
    while pending:
        name = pending.pop()
        if name in retained:
            continue
        if name not in files:
            raise ValueError(f"Missing runtime root: {name}")
        report = evidence / (files[name].name + ".imports.txt")
        raw = report.read_bytes()
        content = raw.decode("utf-16" if raw.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig")
        if "Image has the following dependencies" not in content:
            raise ValueError(f"Invalid dependency report: {name}")
        retained.add(name)
        for dep in re.findall(r"^\s*([\w.\-]+\.dll)\s*$", content, re.I | re.M):
            key = dep.lower()
            if key in files:
                pending.append(key)
            elif key.startswith(("ggml", "llama")):
                raise ValueError(f"Missing native dependency: {dep}")
    return [files[name] for name in sorted(retained)]

def stage(package, evidence, output, roots):
    keep = closure(package, evidence, roots)
    output.mkdir(exist_ok=False)
    for p in keep:
        shutil.copy2(p, output / p.name)
    size = sum(p.stat().st_size for p in keep)
    return {"status": "UNVERIFIED_DYNAMIC_LOADS", "bytes": size,
            "within_limit": size <= 49901568, "retained": [p.name for p in keep],
            "excluded": sorted(p.name for p in package.iterdir() if p.is_file() and p not in keep)}

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("package", type=Path)
    p.add_argument("evidence", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("roots", nargs="+")
    a = p.parse_args()
    print(json.dumps(stage(a.package, a.evidence, a.output, a.roots), indent=2))
