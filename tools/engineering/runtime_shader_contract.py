"""Opt-in Runtime/Shader contract inspection and integrity-only candidate receipts.

This module does NOT build native code, prove shader/loader compatibility, or
issue a trusted launch permit. It never writes to the source tree or Cargo registry.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile

from package_modular_preview import RUNTIME

SCHEMA = "drm.runtime-shader-candidate.v1"
TOOLCHAIN = {"rust": "1.100.1", "cmakeGenerator": "Ninja", "architecture": "x86_64-pc-windows-msvc"}
BUDGET = 49_901_568
SOURCE_FILES = (
    "tools/llama-native/Cargo.lock",
    "tools/llama-native/Cargo.toml",
    "tools/engineering/shader_pack.py",
    "tools/engineering/drm-shader-loader.h",
    "tools/engineering/verify_shader_artifact.py",
)
HEX64 = re.compile(r"[0-9a-f]{64}\Z")
HEX40 = re.compile(r"[0-9a-f]{40}\Z")


def _hash(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _regular_file(path: Path) -> bytes:
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"Not a regular non-symlink file: {path.name}")
    return path.read_bytes()


def _exact_files(folder: Path) -> dict[str, dict[str, object]]:
    if folder.is_symlink() or not folder.is_dir():
        raise ValueError("Runtime directory must be a non-symlink directory")
    present = [x.name for x in folder.iterdir()]
    if sorted(present) != sorted(RUNTIME):
        raise ValueError("Runtime assets must be exactly the eight declared files")
    # Windows is case-insensitive; fail closed on ambiguous names even on POSIX.
    if len(set(n.casefold() for n in present)) != len(RUNTIME):
        raise ValueError("Ambiguous runtime names")
    outputs = {}
    total = 0
    for name in RUNTIME:
        data = _regular_file(folder / name)
        if not data:
            raise ValueError(f"Empty runtime asset: {name}")
        if name == "drm-shaders.pack":
            if len(data) < 12 or data[:8] != b"DRMSPK01" or not 0 < struct.unpack("<I", data[8:12])[0] <= 10000:
                raise ValueError("Invalid shader pack header (full decoding is a separate Windows gate)")
        outputs[name] = {"bytes": len(data), "sha256": _hash(data)}
        total += len(data)
    if total > BUDGET:
        raise ValueError(f"Runtime size budget exceeded: {total} > {BUDGET}")
    return outputs


def source_identity(source: Path, source_sha: str) -> dict[str, object]:
    if not HEX40.fullmatch(source_sha):
        raise ValueError("Expected lowercase full 40-character source SHA")
    fingerprints = {}
    for relative in SOURCE_FILES:
        contents = _regular_file(source / relative)
        if not contents:
            raise ValueError(f"Empty source input: {relative}")
        fingerprints[relative] = _hash(contents)
    return {"sourceSha": source_sha, "inputSha256": fingerprints, "toolchain": dict(TOOLCHAIN)}


def _group_id(identity: dict[str, object], assets: dict[str, object]) -> str:
    # A content grouping key, not a proof of native build provenance.
    payload = json.dumps({"identity": identity, "assets": assets}, sort_keys=True, separators=(",", ":"))
    return _hash(payload.encode("utf-8"))


def make_candidate(source: Path, source_sha: str, folder: Path) -> dict[str, object]:
    identity = source_identity(source, source_sha)
    assets = _exact_files(folder)
    return {
        "schema": SCHEMA,
        "status": "CANDIDATE_UNVERIFIED",
        "trust": "integrity-only-no-compile-or-compatibility-proof",
        "identity": identity,
        "assets": assets,
        "groupSha256": _group_id(identity, assets),
    }


def verify_candidate(manifest: dict[str, object], folder: Path, source: Path | None = None) -> None:
    if not isinstance(manifest, dict) or set(manifest) != {"schema", "status", "trust", "identity", "assets", "groupSha256"}:
        raise ValueError("Unexpected manifest keys")
    if (manifest["schema"], manifest["status"], manifest["trust"]) != (
        SCHEMA, "CANDIDATE_UNVERIFIED", "integrity-only-no-compile-or-compatibility-proof"
    ):
        raise ValueError("Manifest cannot claim trusted source-built status")
    identity = manifest["identity"]
    if not isinstance(identity, dict) or set(identity) != {"sourceSha", "inputSha256", "toolchain"}:
        raise ValueError("Invalid source identity")
    if not isinstance(identity["sourceSha"], str) or not HEX40.fullmatch(identity["sourceSha"]):
        raise ValueError("Invalid source SHA")
    hashes = identity["inputSha256"]
    if not isinstance(hashes, dict) or set(hashes) != set(SOURCE_FILES) or any(
        not isinstance(h, str) or not HEX64.fullmatch(h) for h in hashes.values()
    ):
        raise ValueError("Invalid source fingerprints")
    if identity["toolchain"] != TOOLCHAIN:
        raise ValueError("Unsupported toolchain identity")
    assets = manifest["assets"]
    if not isinstance(assets, dict) or set(assets) != set(RUNTIME):
        raise ValueError("Invalid asset inventory")
    for a in assets.values():
        if not isinstance(a, dict) or set(a) != {"bytes", "sha256"} or type(a["bytes"]) is not int or a["bytes"] <= 0 or not isinstance(a["sha256"], str) or not HEX64.fullmatch(a["sha256"]):
            raise ValueError("Invalid asset digest entry")
    group = manifest["groupSha256"]
    if not isinstance(group, str) or not HEX64.fullmatch(group) or group != _group_id(identity, assets):
        raise ValueError("Candidate group digest mismatch")
    if assets != _exact_files(folder):
        raise ValueError("Candidate runtime bytes differ from receipt")
    if source is not None and identity != source_identity(source, identity["sourceSha"]):
        raise ValueError("Source fingerprint changed")


def plan(source: Path, source_sha: str) -> dict[str, object]:
    identity = source_identity(source, source_sha)
    return {
        "schema": SCHEMA,
        "status": "PLAN_ONLY_NOT_RUN",
        "identity": identity,
        "runtimeAssets": list(RUNTIME),
        "maxRuntimeBytes": BUDGET,
        "coupling": "runtime-and-shader-must-be-built-as-one-compatible-group",
        "windowsEnvironment": {
            "LLAMA_BUILD_SHARED_LIBS": "1", "GGML_NATIVE": "OFF", "GGML_CCACHE": "OFF",
            "CMAKE_GENERATOR": "Ninja", "CMAKE_BUILD_PARALLEL_LEVEL": "1",
            "DRM_SHADER_RAW_DIR": "<isolated-absolute-path>",
            "CARGO_TARGET_DIR": "<isolated-absolute-path>",
            "CARGO_HOME": "<isolated-cargo-registry-copy>",
        },
        "recipe": [
            ["python", "tools/engineering/shader_pack.py", "patch", "<isolated-llama-cpp-sys-2-0.1.161>"],
            ["cargo", "+1.100.1", "build", "--manifest-path", "tools/llama-native/Cargo.toml", "--release", "--locked", "--offline", "--features", "local-worker,vulkan", "--bin", "drm-stdio-local-worker"],
            ["python", "tools/engineering/shader_pack.py", "pack", "<isolated-raw-spv-directory>", "<isolated-output>/drm-shaders.pack"],
        ],
        "verification": "Build separately; run Windows verify_shader_artifact.py, native loader/pack compatibility, PE closure and real CI before trust",
    }


def _atomic_json(target: Path, value: dict[str, object]) -> None:
    if target.is_symlink():
        raise ValueError("Refuse to replace manifest symlink")
    fd, temp = tempfile.mkstemp(prefix=".drm-candidate-", suffix=".json", dir=target.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(value, f, sort_keys=True, indent=2)
            f.write("\n")
        os.replace(temp, target)
    finally:
        if os.path.exists(temp):
            os.unlink(temp)


def _head(source: Path) -> str:
    result = subprocess.run(["git", "-C", str(source), "rev-parse", "HEAD"], capture_output=True, text=True, check=True)
    sha = result.stdout.strip()
    if not HEX40.fullmatch(sha):
        raise ValueError("Git source revision missing or invalid")
    dirty = subprocess.run(["git", "-C", str(source), "status", "--porcelain", "--untracked-files=no"], capture_output=True, text=True, check=True)
    if dirty.stdout.strip():
        raise ValueError("Tracked source files are dirty")
    return sha


def verify_release(assets: Path, sums: Path) -> dict[str, str]:
    """Cross-check a runtime folder against the one-click updater SHA256SUMS.txt manifest.

    Pure drmLLMstudio check: the updater downloads only changed files by comparing
    local SHA-256 with this manifest. This command verifies local assets match it.
    """
    text = _regular_file(sums).decode("utf-8")
    expected: dict[str, str] = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(None, 1)
        if len(parts) != 2 or not HEX64.fullmatch(parts[0]):
            raise ValueError(f"Malformed SHA256SUMS line: {line!r}")
        name = parts[1].strip().lstrip("*")
        if name in expected:
            raise ValueError(f"Duplicate entry in SHA256SUMS: {name}")
        expected[name] = parts[0]
    if not expected:
        raise ValueError("SHA256SUMS manifest is empty")
    actual = _exact_files(assets)
    if set(actual) != set(expected):
        raise ValueError("Runtime inventory does not match SHA256SUMS manifest entries")
    for name, digest in expected.items():
        if actual[name]["sha256"] != digest:
            raise ValueError(f"SHA-256 mismatch vs release manifest: {name}")
    return expected


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    p = sub.add_parser("plan", help="Read-only Windows native recipe inspection; DOES NOT execute")
    s = sub.add_parser("seal-candidate", help="Integrity-only receipt; NEVER authorizes launch")
    v = sub.add_parser("verify-candidate", help="Compare receipt hashes; DOES NOT prove native compatibility")
    r = sub.add_parser("verify-release", help="Cross-check assets against one-click updater SHA256SUMS.txt")
    r.add_argument("--assets", required=True, type=Path)
    r.add_argument("--sums", required=True, type=Path, help="Path to release SHA256SUMS.txt")
    for item in (p, s):
        item.add_argument("--source", required=True, type=Path)
    s.add_argument("--assets", required=True, type=Path)
    s.add_argument("--output", required=True, type=Path)
    v.add_argument("--assets", required=True, type=Path)
    v.add_argument("--receipt", required=True, type=Path)
    v.add_argument("--source", type=Path)
    args = parser.parse_args(argv)
    try:
        if args.action == "plan":
            print(json.dumps(plan(args.source, _head(args.source)), sort_keys=True, indent=2))
        elif args.action == "seal-candidate":
            if args.output.parent.resolve() == args.assets.resolve() or args.output.parent.resolve() == args.source.resolve():
                raise ValueError("Place receipt outside source and runtime output directories")
            _atomic_json(args.output, make_candidate(args.source, _head(args.source), args.assets))
            print("CANDIDATE_UNVERIFIED: SHA receipt written, no native build/loader compatibility proof")
        else:
            receipt = json.loads(_regular_file(args.receipt))
            verify_candidate(receipt, args.assets, args.source)
            print("PASS integrity-only SHA receipt; native build and shader compatibility NOT VERIFIED")
        if args.action == "verify-release":
            matched = verify_release(args.assets, args.sums)
            print(f"PASS release manifest: {len(matched)} assets match SHA256SUMS.txt")
        return 0
    except (OSError, ValueError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        parser.exit(1, f"Runtime/Shader contract FAIL: {error}\n")


if __name__ == "__main__":
    raise SystemExit(main())
