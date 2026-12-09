"""Capture provenance for a trusted clean checkout, not a restorable image."""
import argparse
import json
import subprocess
from pathlib import Path
from environment_fingerprint import collect, digest

def git(repo,*args):
    return subprocess.check_output(["git","-C",str(repo),*args],timeout=30).decode("utf-8",errors="strict").strip()

def capture(repo):
    repo=Path(repo).resolve()
    if Path(git(repo,"rev-parse","--show-toplevel")).resolve()!=repo:
        raise ValueError("repository root required")
    commit=git(repo,"rev-parse","HEAD")
    if git(repo,"status","--porcelain","--untracked-files=all"):
        raise ValueError("clean checkout required")
    env=collect(repo)
    if git(repo,"rev-parse","HEAD")!=commit or git(repo,"status","--porcelain","--untracked-files=all"):
        raise ValueError("checkout changed during capture")
    manifest={"schema":1,"kind":"provenance-only","commit":commit,
              "environment":env["manifest"],"environment_fingerprint":env["fingerprint"]}
    return {"manifest":manifest,"snapshot_id":digest(manifest),
            "warning":"Not a restorable image. Ignored files and full toolchain state are not captured."}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("repo",type=Path)
    print(json.dumps(capture(p.parse_args().repo),indent=2))
