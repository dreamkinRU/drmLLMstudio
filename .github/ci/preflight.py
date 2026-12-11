"""Fail closed before dependent builds."""
import argparse
import os
from pathlib import Path
import subprocess

def check(expected, manifest, version, run=subprocess.check_output):
    def command(*args):
        return run(args, text=True).strip()
    if not expected or command("git", "rev-parse", "HEAD") != expected:
        raise ValueError("checkout SHA mismatch")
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
    a = p.parse_args()
    check(os.environ.get("GITHUB_SHA"), a.manifest, a.version)
