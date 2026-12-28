#!/usr/bin/env python3
"""Verify Cargo.lock registry checksums against cargo vendor directories and .crate archives.

Run from the repository root:
  python tools/engineering/verify_locks.py --vendor /path/to/vendor --crate-dir /path/to/crates

The vendor may use normal or --versioned-dirs layout. --crate-dir is a flat directory
of <name>-<version>.crate archives. Cargo-omitted archive-only .gitignore and
.gitattributes files are reported separately after the archive lock checksum passes.
No network or subprocess is used.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import sys
import tarfile

DEFAULT_LOCKFILES = (
    "Cargo.lock",
    "apps/desktop/src-tauri/Cargo.lock",
    "tools/llama-native/Cargo.lock",
    "tools/sandbox-compat/Cargo.lock",
)
HEX64 = re.compile(r"[0-9a-f]{64}\Z")


class VerificationError(ValueError):
    pass


def _directory(path: Path, label: str) -> Path:
    if path.is_symlink() or not path.is_dir():
        raise VerificationError(f"{label} is not a regular non-symlink directory: {path}")
    return path


def _file(path: Path, label: str) -> Path:
    if path.is_symlink() or not path.is_file():
        raise VerificationError(f"{label} is not a regular non-symlink file: {path}")
    return path


def _digest_stream(stream) -> str:
    digest = hashlib.sha256()
    for chunk in iter(lambda: stream.read(1024 * 1024), b""):
        digest.update(chunk)
    return digest.hexdigest()


def _digest(path: Path) -> str:
    with path.open("rb") as stream:
        return _digest_stream(stream)


def _component(value: object, label: str) -> str:
    if not isinstance(value, str) or not value or value != value.strip():
        raise VerificationError(f"Invalid {label}")
    if value in {".", ".."} or any(char in value for char in ("/", "\\", "\0", ":")):
        raise VerificationError(f"Unsafe {label}: {value!r}")
    return value


def _relative_parts(value: object) -> tuple[str, ...]:
    if not isinstance(value, str) or not value or "\\" in value or "\0" in value:
        raise VerificationError(f"Invalid vendored file path: {value!r}")
    parts = tuple(value.split("/"))
    if any(part in {"", ".", ".."} or ":" in part for part in parts):
        raise VerificationError(f"Unsafe vendored file path: {value!r}")
    if parts == (".cargo-checksum.json",):
        raise VerificationError("Checksum manifest cannot list itself")
    return parts


def _regular_at(root: Path, parts: tuple[str, ...]) -> Path:
    current = root
    for part in parts[:-1]:
        current = current / part
        if current.is_symlink() or not current.is_dir():
            raise VerificationError(f"Unsafe vendored parent directory: {current}")
    return _file(current / parts[-1], "Vendored file")


def _lock_entries(lockfile: Path) -> list[dict[str, str | None]]:
    try:
        text = _file(lockfile, "Lockfile").read_text(encoding="utf-8")
    except UnicodeError as error:
        raise VerificationError(f"Cannot decode lockfile {lockfile}: {error}") from error
    blocks = text.split("[[package]]")
    if len(blocks) == 1:
        raise VerificationError(f"Lockfile has no package array: {lockfile}")
    entries: list[dict[str, str | None]] = []
    for block in blocks[1:]:
        def field(name: str, required: bool = True) -> str | None:
            values = re.findall(rf'(?m)^{re.escape(name)} = "([^"]*)"$', block)
            if len(values) > 1 or required and not values:
                raise VerificationError(f"Invalid or duplicate {name} in {lockfile}")
            return values[0] if values else None
        entries.append({
            "name": field("name"),
            "version": field("version"),
            "source": field("source", required=False),
            "checksum": field("checksum", required=False),
        })
    return entries


def _load_packages(lockfiles: list[Path]) -> tuple[list[dict[str, str]], list[dict[str, object]]]:
    packages: dict[tuple[str, str], dict[str, str]] = {}
    reports: list[dict[str, object]] = []
    for lockfile in lockfiles:
        entries = _lock_entries(lockfile)
        seen: set[tuple[str, str]] = set()
        registry = 0
        workspace = 0
        for entry in entries:
            if not isinstance(entry, dict):
                raise VerificationError(f"Invalid package entry in {lockfile}")
            name = _component(entry.get("name"), "package name")
            version = _component(entry.get("version"), "package version")
            identity = (name, version)
            if identity in seen:
                raise VerificationError(f"Duplicate package {name} {version} in {lockfile}")
            seen.add(identity)
            source = entry.get("source")
            if source is None:
                workspace += 1
                continue
            if not isinstance(source, str) or not source.startswith("registry+"):
                raise VerificationError(f"Unsupported non-registry source for {name} {version}: {source!r}")
            checksum = entry.get("checksum")
            if not isinstance(checksum, str) or not HEX64.fullmatch(checksum):
                raise VerificationError(f"Invalid registry checksum for {name} {version}")
            registry += 1
            previous = packages.get(identity)
            if previous is not None:
                if previous["source"] != source or previous["checksum"] != checksum:
                    raise VerificationError(f"Conflicting lock entries for {name} {version}")
                previous["lockfiles"] += f", {lockfile}"
                continue
            packages[identity] = {
                "name": name,
                "version": version,
                "source": source,
                "checksum": checksum,
                "lockfiles": str(lockfile),
            }
        reports.append({
            "path": str(lockfile),
            "packages": len(entries),
            "registryPackages": registry,
            "workspacePackages": workspace,
        })
    return sorted(packages.values(), key=lambda item: (item["name"], item["version"])), reports


def _package_directory(vendor: Path, package: dict[str, str], packages: list[dict[str, str]]) -> Path:
    name = package["name"]
    version = package["version"]
    versioned = vendor / f"{name}-{version}"
    unversioned = vendor / name
    versioned_present = versioned.exists() or versioned.is_symlink()
    unversioned_present = unversioned.exists() or unversioned.is_symlink()
    if versioned_present and unversioned_present:
        raise VerificationError(f"Ambiguous both vendor layouts for {name} {version}")
    if versioned_present:
        return _directory(versioned, "Versioned vendor package")
    if unversioned_present:
        if sum(item["name"] == name for item in packages) != 1:
            raise VerificationError(f"Ambiguous unversioned vendor directory for {name}")
        return _directory(unversioned, "Unversioned vendor package")
    raise VerificationError(f"Missing vendor directory for {name} {version}")


def _actual_files(root: Path) -> set[tuple[str, ...]]:
    actual: set[tuple[str, ...]] = set()
    for current, directories, files in os.walk(root, followlinks=False):
        parent = Path(current)
        for name in directories:
            path = parent / name
            if path.is_symlink():
                raise VerificationError(f"Symlink vendor directory: {path}")
        for name in files:
            path = parent / name
            relative = path.relative_to(root).as_posix()
            if relative == ".cargo-checksum.json":
                continue
            _file(path, "Vendored file")
            actual.add(tuple(relative.split("/")))
    return actual


def _verify_manifest(package: dict[str, str], directory: Path) -> int:
    manifest_path = _file(directory / ".cargo-checksum.json", "Vendor checksum manifest")
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, UnicodeError) as error:
        raise VerificationError(f"Cannot parse {manifest_path}: {error}") from error
    if not isinstance(manifest, dict) or not {"files", "package"}.issubset(manifest):
        raise VerificationError(f"Invalid checksum manifest: {manifest_path}")
    if manifest["package"] != package["checksum"]:
        raise VerificationError(f"Lock/vendor package checksum mismatch for {package['name']} {package['version']}")
    files = manifest["files"]
    if not isinstance(files, dict):
        raise VerificationError(f"Invalid files map: {manifest_path}")
    declared: dict[tuple[str, ...], str] = {}
    for relative, checksum in files.items():
        parts = _relative_parts(relative)
        if not isinstance(checksum, str) or not HEX64.fullmatch(checksum):
            raise VerificationError(f"Invalid file checksum for {package['name']} {relative!r}")
        declared[parts] = checksum
    actual = _actual_files(directory)
    if declared.keys() != actual:
        missing = sorted("/".join(parts) for parts in declared.keys() - actual)
        unlisted = sorted("/".join(parts) for parts in actual - declared.keys())
        raise VerificationError(
            f"Vendor file set mismatch for {package['name']} {package['version']}; "
            f"missing={missing[:5]} unlisted={unlisted[:5]}"
        )
    for parts, expected in declared.items():
        path = _regular_at(directory, parts)
        if _digest(path) != expected:
            raise VerificationError(f"Vendored file hash mismatch: {path}")
    return len(declared)


def _verify_archive(package: dict[str, str], directory: Path, archive: Path) -> tuple[int, int]:
    root = f"{package['name']}-{package['version']}"
    members: dict[tuple[str, ...], tarfile.TarInfo] = {}
    try:
        with tarfile.open(archive, mode="r:gz") as bundle:
            for member in bundle:
                member_name = member.name[:-1] if member.isdir() and member.name.endswith("/") else member.name
                parts = _relative_parts(member_name)
                if not parts or parts[0] != root:
                    raise VerificationError(f"Unexpected crate archive root: {member.name}")
                if member.isdir():
                    continue
                if not member.isfile() or len(parts) == 1:
                    raise VerificationError(f"Unsupported crate archive member: {member.name}")
                relative = parts[1:]
                if relative == (".cargo-checksum.json",) or relative in members:
                    raise VerificationError(f"Duplicate or forbidden crate archive member: {member.name}")
                members[relative] = member
            actual = _actual_files(directory)
            omitted = {
                parts
                for parts in members.keys() - actual
                if parts[-1] in {".gitignore", ".gitattributes"}
            }
            missing = members.keys() - actual - omitted
            unlisted = actual - members.keys()
            if missing or unlisted:
                raise VerificationError(
                    f"Archive/vendor file set mismatch for {package['name']} {package['version']}; "
                    f"missing={sorted('/'.join(parts) for parts in missing)[:5]} "
                    f"unlisted={sorted('/'.join(parts) for parts in unlisted)[:5]}"
                )
            for relative in sorted(actual):
                member = members[relative]
                extracted = bundle.extractfile(member)
                if extracted is None:
                    raise VerificationError(f"Cannot read crate archive member: {member.name}")
                with extracted:
                    archived_digest = _digest_stream(extracted)
                vendor_digest = _digest(_regular_at(directory, relative))
                if archived_digest != vendor_digest:
                    raise VerificationError(f"Archive/vendor file hash mismatch: {member.name}")
    except (tarfile.TarError, EOFError) as error:
        raise VerificationError(f"Cannot read crate archive {archive}: {error}") from error
    return len(actual), len(omitted)


def verify(lockfiles: list[Path], vendor: Path, crate_dir: Path) -> dict[str, object]:
    _directory(vendor, "Vendor root")
    _directory(crate_dir, "Crate archive root")
    packages, reports = _load_packages(lockfiles)
    verified_files = 0
    verified_archive_files = 0
    cargo_omitted_archive_files = 0
    package_reports = []
    for package in packages:
        directory = _package_directory(vendor, package, packages)
        file_count = _verify_manifest(package, directory)
        verified_files += file_count
        archive = _file(
            crate_dir / f"{package['name']}-{package['version']}.crate",
            "Crate archive",
        )
        if _digest(archive) != package["checksum"]:
            raise VerificationError(f"Crate archive hash mismatch: {archive}")
        archive_count, omitted_count = _verify_archive(package, directory, archive)
        verified_archive_files += archive_count
        cargo_omitted_archive_files += omitted_count
        package_reports.append({
            "name": package["name"],
            "version": package["version"],
            "source": package["source"],
            "checksum": package["checksum"],
            "lockfiles": package["lockfiles"],
            "verifiedFiles": file_count,
            "verifiedArchiveFiles": archive_count,
            "cargoOmittedArchiveFiles": omitted_count,
        })
    return {
        "schema": "drm.verify-locks.v1",
        "status": "PASS",
        "scope": "lock-checksums-and-vendor-bytes-only-not-provenance-or-signature",
        "lockfiles": reports,
        "packages": package_reports,
        "registryPackages": len(packages),
        "packageReferences": sum(int(report["registryPackages"]) for report in reports),
        "crateArchives": len(packages),
        "verifiedFiles": verified_files,
        "verifiedArchiveFiles": verified_archive_files,
        "cargoOmittedArchiveFiles": cargo_omitted_archive_files,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--vendor", type=Path, required=True)
    parser.add_argument("--crate-dir", type=Path, required=True)
    parser.add_argument("--lockfile", type=Path, action="append", dest="lockfiles")
    args = parser.parse_args(argv)
    lockfiles = args.lockfiles or [Path(path) for path in DEFAULT_LOCKFILES]
    try:
        report = verify(lockfiles, args.vendor, args.crate_dir)
    except (VerificationError, OSError) as error:
        print(f"FAIL {error}", file=sys.stderr)
        return 1
    print(json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
