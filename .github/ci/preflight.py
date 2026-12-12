"""Fail closed before dependent builds."""
import argparse
import os
from pathlib import Path
import subprocess

def check(expected, manifest, version, run=subprocess.check_output):
    def command(*args):
        try:
            return run(args, encoding="utf-8").strip()
        except subprocess.CalledProcessError as exc:
            if "fmt" in args and exc.output:
                print(exc.output)
            raise
    actual = command("git", "rev-parse", "HEAD")
    if not expected or actual != expected:
        # Both values are public commit IDs, never credentials. Keep this gate fail-closed.
        raise ValueError(f"checkout SHA mismatch: expected={expected!r}, actual={actual!r}, cwd={os.getcwd()!r}")
    if not command("rustc", "+"+version, "--version").startswith("rustc "+version+" "):
        raise ValueError("Rust version mismatch")
    if not command("cargo", "+"+version, "--version").startswith("cargo "+version+" "):
        raise ValueError("Cargo version mismatch")
    if not Path(manifest).with_name("Cargo.lock").is_file():
        raise ValueError("missing Cargo.lock")
    command("cargo", "+"+version, "fmt", "--manifest-path", manifest, "--all", "--", "--check")
    command("cargo", "+"+version, "metadata", "--manifest-path", manifest, "--locked", "--format-version", "1")
    print("CI-PREFLIGHT PASS")

if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("manifest")
    p.add_argument("version")
    p.add_argument("--expected-sha", default=None, help="Pinned checkout SHA for explicit-HEAD benchmark jobs")
    a = p.parse_args()
    check(a.expected_sha if a.expected_sha is not None else os.environ.get("GITHUB_SHA"), a.manifest, a.version)
