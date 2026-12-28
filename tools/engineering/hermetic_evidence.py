#!/usr/bin/env python3
"""Prepare and certify an isolated offline CPU worker compile evidence bundle."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
from urllib.parse import urlparse

SHA40 = re.compile(r"[0-9a-f]{40}\Z")
HEX64 = re.compile(r"[0-9a-f]{64}\Z")


class EvidenceError(ValueError):
    pass


def _file(path: Path, label: str) -> Path:
    if path.is_symlink() or not path.is_file():
        raise EvidenceError(f"{label} is not a regular non-symlink file: {path}")
    return path


def _directory(path: Path, label: str) -> Path:
    if path.is_symlink() or not path.is_dir():
        raise EvidenceError(f"{label} is not a regular non-symlink directory: {path}")
    return path


def _digest(path: Path) -> str:
    digest = hashlib.sha256()
    with _file(path, "Evidence file").open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _file_record(path: Path, label: str) -> dict[str, object]:
    _file(path, label)
    return {"label": label, "bytes": path.stat().st_size, "sha256": _digest(path)}


def _load(path: Path, label: str) -> dict[str, object]:
    try:
        value = json.loads(_file(path, label).read_text(encoding="utf-8"))
    except (json.JSONDecodeError, UnicodeError) as error:
        raise EvidenceError(f"Invalid {label}: {error}") from error
    if not isinstance(value, dict):
        raise EvidenceError(f"{label} must contain a JSON object")
    return value


def _vendor_tree(root: Path) -> dict[str, object]:
    _directory(root, "Vendor root")
    digest = hashlib.sha256()
    files: list[tuple[str, Path]] = []
    for current, directories, names in os.walk(root, followlinks=False):
        parent = Path(current)
        for name in directories:
            path = parent / name
            if path.is_symlink():
                raise EvidenceError(f"Symlink vendor directory: {path}")
        for name in names:
            path = parent / name
            _file(path, "Vendor file")
            files.append((path.relative_to(root).as_posix(), path))
    for relative, path in sorted(files):
        digest.update(relative.encode("utf-8"))
        digest.update(b"\0")
        digest.update(str(path.stat().st_size).encode("ascii"))
        digest.update(b"\0")
        with path.open("rb") as stream:
            for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                digest.update(chunk)
    return {"files": len(files), "sha256": digest.hexdigest()}


def prepare(cargo_home: Path, vendor: Path, crate_dir: Path) -> dict[str, object]:
    _directory(cargo_home, "Cargo home")
    _directory(vendor, "Vendor root")
    _directory(crate_dir, "Crate archive directory")
    if any(crate_dir.iterdir()):
        raise EvidenceError("Crate archive directory must be empty")
    cache = cargo_home / "registry" / "cache"
    _directory(cache, "Cargo registry archive cache")
    archives: dict[str, Path] = {}
    for current, directories, files in os.walk(cache, followlinks=False):
        parent = Path(current)
        for name in directories:
            if (parent / name).is_symlink():
                raise EvidenceError("Symlink in Cargo registry cache")
        for name in files:
            if not name.endswith(".crate"):
                continue
            source = _file(parent / name, "Crate archive")
            if name in archives:
                raise EvidenceError(f"Duplicate crate archive filename: {name}")
            archives[name] = source
    if not archives:
        raise EvidenceError("No .crate archives found after cargo fetch")
    for name, source in sorted(archives.items()):
        shutil.copyfile(source, crate_dir / name)
    vendor_value = vendor.resolve().as_posix().replace('"', '\\"')
    config = (
        "[source.crates-io]\n"
        "replace-with = \"vendored-sources\"\n"
        "[source.vendored-sources]\n"
        f"directory = \"{vendor_value}\"\n"
        "[net]\n"
        "offline = true\n"
    )
    config_path = cargo_home / "config.toml"
    if config_path.is_symlink():
        raise EvidenceError("Cargo config must not be a symlink")
    config_path.write_text(config, encoding="utf-8")
    return {
        "schema": "drm.hermetic-prepare.v1",
        "status": "PASS",
        "crateArchives": len(archives),
        "cargoConfig": _file_record(config_path, "cargo-config"),
    }


def _verify_firewall(report: dict[str, object]) -> None:
    if report.get("schema") != "drm.hermetic-network.v1" or report.get("status") != "PASS":
        raise EvidenceError("Network denial evidence is not PASS")
    before = report.get("before")
    during = report.get("during")
    after = report.get("after")
    if not isinstance(before, dict) or before.get("present") is not False:
        raise EvidenceError("Firewall rule existed before the build")
    if not isinstance(during, dict) or during.get("present") is not True:
        raise EvidenceError("Firewall rule was not observed during build")
    if during.get("enabled") is not True or during.get("action") != "Block" or during.get("direction") != "Outbound":
        raise EvidenceError("Outbound firewall block was not observed")
    if not isinstance(after, dict) or after.get("present") is not False:
        raise EvidenceError("Firewall rule was not removed after build")
    if report.get("cargoOffline") != "true":
        raise EvidenceError("CARGO_NET_OFFLINE was not true")
    proxies = report.get("loopbackProxy")
    if not isinstance(proxies, dict):
        raise EvidenceError("Loopback proxy evidence is missing")
    for name in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"):
        value = proxies.get(name)
        if not isinstance(value, str):
            raise EvidenceError(f"Missing {name} evidence")
        parsed = urlparse(value)
        if parsed.hostname not in {"127.0.0.1", "localhost"} or parsed.port != 9:
            raise EvidenceError(f"{name} is not a loopback discard proxy")


def capture(args: argparse.Namespace) -> dict[str, object]:
    if not SHA40.fullmatch(args.source_sha):
        raise EvidenceError("source-sha must be exact lowercase 40-hex")
    root = args.root.resolve()
    verification = _load(args.verify_locks, "verify-locks report")
    if verification.get("schema") != "drm.verify-locks.v1" or verification.get("status") != "PASS":
        raise EvidenceError("Lock/vendor verification is not PASS")
    if not verification.get("registryPackages"):
        raise EvidenceError("Lock/vendor verification has no registry packages")
    firewall = _load(args.firewall, "firewall report")
    _verify_firewall(firewall)
    _file(args.tool_versions, "Tool versions")
    if args.tool_versions.stat().st_size == 0:
        raise EvidenceError("Tool versions file is empty")
    worker = _file(args.worker, "Worker binary")
    with worker.open("rb") as stream:
        if stream.read(2) != b"MZ":
            raise EvidenceError("Worker is not a PE image")
    files = [
        _file_record(root / "tools/llama-native/Cargo.lock", "source-lockfile"),
        _file_record(root / "tools/llama-native/Cargo.toml", "source-manifest"),
        _file_record(root / "tools/llama-native/src/bin/drm-stdio-local-worker.rs", "worker-source"),
        _file_record(root / "crates/drm-llm/Cargo.toml", "path-dependency-manifest"),
        _file_record(args.vendor_config, "cargo-vendor-output"),
        _file_record(args.cargo_config, "cargo-config"),
        _file_record(args.build_script, "offline-build-script"),
        _file_record(args.verify_locks, "verify-locks-report"),
        _file_record(args.firewall, "network-denial-report"),
        _file_record(args.tool_versions, "tool-versions"),
        _file_record(worker, "worker-binary"),
    ]
    for record in files:
        if not HEX64.fullmatch(str(record["sha256"])):
            raise EvidenceError("Invalid evidence digest")
    return {
        "schema": "drm.hermetic-worker-build.v1",
        "status": "PASS_OFFLINE_CPU_WORKER_COMPILE_ONLY",
        "scope": "offline-cpu-worker-compile-only-not-runtime-shader-vulkan-or-physical-acceptance",
        "sourceSha": args.source_sha,
        "target": "x86_64-pc-windows-msvc",
        "features": ["local-worker"],
        "runner": {"isolation": "github-hosted-ephemeral", "image": args.runner_image},
        "network": {"cargoOffline": True, "outboundFirewallBlockObserved": True, "outboundFirewallRemoved": True, "proxy": "loopback-discard"},
        "vendorTree": _vendor_tree(args.vendor),
        "files": files,
        "runtimeShaderVulkanStatus": "NOT_RUN",
        "physicalWindows10Rx7800Xt": "NOT_RUN",
        "issue354": "OPEN_PREPARATION_ONLY",
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    prepare_parser = subparsers.add_parser("prepare")
    prepare_parser.add_argument("--cargo-home", type=Path, required=True)
    prepare_parser.add_argument("--vendor", type=Path, required=True)
    prepare_parser.add_argument("--crate-dir", type=Path, required=True)
    capture_parser = subparsers.add_parser("capture")
    capture_parser.add_argument("--root", type=Path, required=True)
    capture_parser.add_argument("--evidence", type=Path, required=True)
    capture_parser.add_argument("--vendor", type=Path, required=True)
    capture_parser.add_argument("--vendor-config", type=Path, required=True)
    capture_parser.add_argument("--cargo-config", type=Path, required=True)
    capture_parser.add_argument("--build-script", type=Path, required=True)
    capture_parser.add_argument("--worker", type=Path, required=True)
    capture_parser.add_argument("--verify-locks", type=Path, required=True)
    capture_parser.add_argument("--firewall", type=Path, required=True)
    capture_parser.add_argument("--tool-versions", type=Path, required=True)
    capture_parser.add_argument("--source-sha", required=True)
    capture_parser.add_argument("--runner-image", required=True)
    capture_parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args(argv)
    try:
        if args.command == "prepare":
            report = prepare(args.cargo_home, args.vendor, args.crate_dir)
            encoded = json.dumps(report, sort_keys=True, indent=2) + "\n"
            print(encoded, end="")
        else:
            report = capture(args)
            _directory(args.evidence, "Evidence directory")
            if args.output.is_symlink():
                raise EvidenceError("Evidence output must not be a symlink")
            args.output.write_text(json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n", encoding="utf-8")
            print(json.dumps({"status": report["status"], "sourceSha": report["sourceSha"], "worker": report["files"][-1]}, sort_keys=True))
        return 0
    except (EvidenceError, OSError) as error:
        print(f"FAIL {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
