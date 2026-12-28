#!/usr/bin/env python3
"""Fail-closed Stable release readiness and publish inventory verification."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path, PurePosixPath

HEX64 = re.compile(r"[0-9a-fA-F]{64}\Z")
SEMVER = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+\Z")
HOLD_MARKER = "<!-- stable-publish: hold -->"
CONFIG = PurePosixPath("apps/desktop/src-tauri/tauri.conf.json")


class ReleaseReadyError(ValueError):
    pass


def _inside(root: Path, relative: str | PurePosixPath) -> Path:
    candidate = PurePosixPath(relative)
    if candidate.is_absolute() or ".." in candidate.parts:
        raise ReleaseReadyError(f"Unsafe repository path: {relative}")
    return root.joinpath(*candidate.parts)


def _regular_file(path: Path, label: str) -> Path:
    if path.is_symlink() or not path.is_file():
        raise ReleaseReadyError(f"{label} is not a regular non-symlink file: {path}")
    return path


def _directory(path: Path, label: str) -> Path:
    if path.is_symlink() or not path.is_dir():
        raise ReleaseReadyError(f"{label} is not a regular non-symlink directory: {path}")
    return path


def _digest(path: Path) -> str:
    digest = hashlib.sha256()
    with _regular_file(path, "Asset").open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _version(root: Path, config: str | PurePosixPath) -> str:
    path = _regular_file(_inside(root, config), "tauri.conf.json")
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, UnicodeError) as error:
        raise ReleaseReadyError(f"Invalid tauri.conf.json: {error}") from error
    version = value.get("version") if isinstance(value, dict) else None
    if not isinstance(version, str) or not SEMVER.fullmatch(version):
        raise ReleaseReadyError("Invalid semantic version in tauri.conf.json")
    return version


def _manifest(root: Path, artifact_dir: Path, sums: str | PurePosixPath) -> list[str]:
    path = _regular_file(_inside(root, sums), "SHA256SUMS.txt")
    try:
        lines = path.read_text(encoding="ascii").splitlines()
    except UnicodeError as error:
        raise ReleaseReadyError(f"SHA256SUMS.txt is not ASCII: {error}") from error
    names: list[str] = []
    seen: set[str] = set()
    for line in lines:
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        parts = stripped.split(None, 1)
        if len(parts) != 2 or not HEX64.fullmatch(parts[0]):
            raise ReleaseReadyError(f"Malformed SHA256SUMS line: {stripped!r}")
        name = parts[1].strip()
        if name.startswith("*"):
            name = name[1:]
        pure = PurePosixPath(name)
        if (
            not name
            or pure.is_absolute()
            or len(pure.parts) != 1
            or name in {".", "..", "SHA256SUMS.txt"}
            or "\\" in name
        ):
            raise ReleaseReadyError(f"Unsafe asset name in SHA256SUMS.txt: {name!r}")
        folded = name.casefold()
        if folded in seen:
            raise ReleaseReadyError(f"Duplicate asset in SHA256SUMS.txt: {name}")
        seen.add(folded)
        asset = _regular_file(artifact_dir / name, f"Asset {name}")
        if _digest(asset) != parts[0].lower():
            raise ReleaseReadyError(f"SHA-256 mismatch for {name}")
        names.append(name)
    if not names:
        raise ReleaseReadyError("SHA256SUMS.txt has no assets")
    return names


def _skin_assets(root: Path, artifact_dir: Path, checksum: str | PurePosixPath) -> list[str]:
    sidecar = _regular_file(_inside(root, checksum), "Skin checksum")
    try:
        parts = sidecar.read_text(encoding="ascii").strip().split()
    except UnicodeError as error:
        raise ReleaseReadyError(f"Skin checksum is not ASCII: {error}") from error
    if len(parts) != 2 or not HEX64.fullmatch(parts[0]):
        raise ReleaseReadyError("Malformed drmSkinStudio.zip.sha256")
    name = parts[1].lstrip("*")
    if name != "drmSkinStudio.zip":
        raise ReleaseReadyError(f"Unexpected skin checksum asset: {name}")
    archive = _regular_file(artifact_dir / name, "Skin archive")
    if _digest(archive) != parts[0].lower():
        raise ReleaseReadyError("Skin archive SHA-256 mismatch")
    return [name, PurePosixPath(checksum).name]


def evaluate(
    root: Path,
    config: str | PurePosixPath = CONFIG,
    notes: str | PurePosixPath | None = None,
    artifact_dir: str | PurePosixPath = ".",
    sums: str | PurePosixPath = "SHA256SUMS.txt",
    skin_checksum: str | PurePosixPath = "drmSkinStudio.zip.sha256",
) -> dict[str, object]:
    root = root.resolve()
    version = _version(root, config)
    expected_notes = PurePosixPath("docs/releases") / f"v{version}.md"
    selected_notes = PurePosixPath(notes) if notes is not None else expected_notes
    if selected_notes != expected_notes:
        raise ReleaseReadyError(f"Release notes version mismatch: expected {expected_notes}, got {selected_notes}")
    notes_path = _regular_file(_inside(root, selected_notes), "Release notes")
    try:
        notes_text = notes_path.read_text(encoding="utf-8")
    except UnicodeError as error:
        raise ReleaseReadyError(f"Release notes are not UTF-8: {error}") from error
    if any(line.strip() == HOLD_MARKER for line in notes_text.splitlines()):
        raise ReleaseReadyError(f"Stable publish is held by {selected_notes}")
    artifacts = _inside(root, artifact_dir)
    _directory(artifacts, "Artifact directory")
    manifest_names = _manifest(root, artifacts, sums)
    skin_names = _skin_assets(root, artifacts, skin_checksum)
    publish_assets = manifest_names + ["SHA256SUMS.txt"] + skin_names
    if len({name.casefold() for name in publish_assets}) != len(publish_assets):
        raise ReleaseReadyError("Duplicate publish asset")
    return {
        "schema": "drm.release-ready.v1",
        "status": "READY",
        "version": version,
        "tag": f"v{version}",
        "notes": selected_notes.as_posix(),
        "manifestAssets": manifest_names,
        "publishAssets": publish_assets,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--config", default=CONFIG.as_posix())
    parser.add_argument("--notes")
    parser.add_argument("--artifact-dir", default=".")
    parser.add_argument("--sums", default="SHA256SUMS.txt")
    parser.add_argument("--skin-checksum", default="drmSkinStudio.zip.sha256")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args(argv)
    try:
        report = evaluate(
            args.root,
            args.config,
            args.notes,
            args.artifact_dir,
            args.sums,
            args.skin_checksum,
        )
        encoded = json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n"
        if args.output:
            _directory(args.output.parent, "Output directory")
            if args.output.is_symlink():
                raise ReleaseReadyError("Output report must not be a symlink")
            args.output.write_text(encoded, encoding="utf-8")
        print(encoded, end="")
        return 0
    except (ReleaseReadyError, OSError) as error:
        print(f"FAIL {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
