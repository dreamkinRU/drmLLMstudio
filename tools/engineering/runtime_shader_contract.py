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
import zlib

from package_modular_preview import RUNTIME
from pe_observation import observe

SCHEMA = "drm.runtime-shader-candidate.v1"
PLAN_SCHEMA = "drm.runtime-shader-hermetic-plan.v1"
INSPECTION_SCHEMA = "drm.runtime-shader-inspection.v1"
TOOLCHAIN = {"rust": "1.100.1", "cmakeGenerator": "Ninja", "architecture": "x86_64-pc-windows-msvc"}
BUDGET = 49_901_568
SOURCE_FILES = (
    "tools/llama-native/Cargo.lock",
    "tools/llama-native/Cargo.toml",
    "tools/engineering/shader_pack.py",
    "tools/engineering/drm-shader-loader.h",
    "tools/engineering/verify_shader_artifact.py",
)
COMPILE_SOURCE_FILES = SOURCE_FILES + (
    "tools/llama-native/src/lib.rs",
    "tools/llama-native/src/bin/drm-stdio-local-worker.rs",
    "crates/drm-llm/Cargo.toml",
    "crates/drm-llm/src/lib.rs",
)
HISTORICAL_RECIPE_SHA = "ebb1389c9bae9424e8907a6a2926a53ac4cc0766"
UPSTREAM_CRATE = "llama-cpp-sys-2"
UPSTREAM_VERSION = "0.1.161"
PE_ROOTS = ("drm-stdio-local-worker.exe", "ggml-vulkan.dll", "llama-common.dll")
SYSTEM_DLLS = frozenset(name.casefold() for name in (
    # Exact documented Windows API-set contract observed in native run 52769975703.
    # This is static classification only; runtime/OS compatibility remains NOT_VERIFIED.
    # No wildcard api-ms-win-* exception: unknown imports continue failing closed.
    "api-ms-win-core-synch-l1-2-0.dll",
    "ADVAPI32.dll", "bcrypt.dll", "cabinet.dll", "d3d12.dll", "dbghelp.dll",
    "dxgi.dll", "imm32.dll", "kernel32.dll", "kernelbase.dll", "msvcp140.dll",
    "msvcrt.dll", "ntdll.dll", "ole32.dll", "oleaut32.dll", "shell32.dll",
    "shlwapi.dll", "user32.dll", "userenv.dll", "version.dll", "vulkan-1.dll",
    "vcruntime140.dll", "vcruntime140_1.dll", "winmm.dll", "ws2_32.dll",
))
HEX64 = re.compile(r"[0-9a-f]{64}\Z")
HEX40 = re.compile(r"[0-9a-f]{40}\Z")
SHADER_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,511}\Z")
DLL_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]*\.dll\Z", re.IGNORECASE)
SPIRV_MAGIC = b"\x03\x02\x23\x07"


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


def _lock_package(source: Path, name: str) -> dict[str, str]:
    # Parse Windows CRLF as the same TOML lines; source_identity still hashes
    # the exact bytes (including line endings) for the candidate fingerprint.
    text = _regular_file(source / "tools/llama-native/Cargo.lock").decode("utf-8").replace("\r\n", "\n")
    matches = []
    for block in text.split("[[package]]")[1:]:
        name_match = re.search(r'(?m)^name = "([^"]+)"$', block)
        if not name_match or name_match.group(1) != name:
            continue
        version = re.search(r'(?m)^version = "([^"]+)"$', block)
        checksum = re.search(r'(?m)^checksum = "([0-9a-f]{64})"$', block)
        if not version or not checksum:
            raise ValueError(f"Incomplete lockfile package: {name}")
        matches.append({"version": version.group(1), "checksum": checksum.group(1)})
    if len(matches) != 1:
        raise ValueError(f"Expected exactly one lockfile package: {name}")
    return matches[0]


def _compile_packages(source: Path) -> dict[str, dict[str, str]]:
    cargo = _regular_file(source / "tools/llama-native/Cargo.toml").decode("utf-8")
    required = (
        'llama-cpp-2 = { version = "=0.1.161", default-features = false }',
        'llama-cpp-sys-2 = { version = "=0.1.161", default-features = false }',
        'vulkan = ["llama-cpp-2/vulkan", "llama-cpp-sys-2/vulkan"]',
        'name = "drm-stdio-local-worker"',
        'required-features = ["local-worker"]',
    )
    if any(item not in cargo for item in required):
        raise ValueError("Native recipe features or pinned crate requirements changed")
    packages = {
        UPSTREAM_CRATE: _lock_package(source, UPSTREAM_CRATE),
        "llama-cpp-2": _lock_package(source, "llama-cpp-2"),
    }
    if packages[UPSTREAM_CRATE]["version"] != UPSTREAM_VERSION or packages["llama-cpp-2"]["version"] != UPSTREAM_VERSION:
        raise ValueError("Unexpected upstream crate version")
    return packages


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


def _rva_location(data: bytes, sections: list[dict[str, object]], rva: int, size: int = 1) -> tuple[int, int]:
    for section in sections:
        delta = rva - int(section["rva"])
        available = min(int(section["raw_size"]), int(section["virtual_size"] or section["raw_size"]))
        if 0 <= delta and delta + size <= available:
            offset = int(section["raw_offset"]) + delta
            if offset >= 0 and offset + size <= len(data):
                return offset, available - delta
    raise ValueError(f"Unmapped PE RVA: 0x{rva:x}")


def _pe_imports(data: bytes) -> tuple[dict[str, object], list[str]]:
    observed = observe(data)
    pe = struct.unpack_from("<I", data, 60)[0]
    optional = pe + 24
    optional_size = struct.unpack_from("<H", data, pe + 20)[0]
    pe32_plus = observed["optional_magic"] == 0x20b
    count_relative = 108 if pe32_plus else 92
    directories_relative = 112 if pe32_plus else 96
    directory_count = struct.unpack_from("<I", data, optional + count_relative)[0]
    if directory_count <= 1:
        return observed, []
    if optional_size < directories_relative + 16:
        raise ValueError("Truncated PE import directory")
    import_rva, import_size = struct.unpack_from("<II", data, optional + directories_relative + 8)
    if not import_rva:
        return observed, []
    if import_size < 20:
        raise ValueError("Invalid PE import directory size")
    sections = observed["sections"]
    imports = set()
    for index in range(min(4096, import_size // 20)):
        descriptor_rva = import_rva + index * 20
        offset, _ = _rva_location(data, sections, descriptor_rva, 20)
        original_thunk, timestamp, forwarder, name_rva, first_thunk = struct.unpack_from("<IIIII", data, offset)
        if not any((original_thunk, timestamp, forwarder, name_rva, first_thunk)):
            return observed, sorted(imports, key=str.casefold)
        if not name_rva or not first_thunk:
            raise ValueError("Invalid PE import descriptor")
        name_offset, available = _rva_location(data, sections, name_rva)
        chunk = data[name_offset:name_offset + min(available, 261)]
        end = chunk.find(b"\0")
        if end <= 0 or end > 260:
            raise ValueError("Invalid PE import name")
        try:
            name = chunk[:end].decode("ascii")
        except UnicodeDecodeError as error:
            raise ValueError("Non-ASCII PE import name") from error
        if not DLL_NAME.fullmatch(name):
            raise ValueError(f"Unsafe PE import name: {name!r}")
        imports.add(name)
    raise ValueError("Unterminated PE import descriptor table")


def _pe_report(folder: Path, assets: dict[str, object]) -> dict[str, object]:
    pe_names = [name for name in RUNTIME if name.lower().endswith((".exe", ".dll"))]
    available = {name.casefold(): name for name in pe_names}
    files = {}
    local_edges = {}
    local_by_key = {}
    system = set()
    for name in pe_names:
        observed, imports = _pe_imports(_regular_file(folder / name))
        if observed["machine"] != 0x8664:
            raise ValueError(f"Unexpected PE machine for {name}: 0x{observed['machine']:x}")
        if observed["sha256"] != assets[name]["sha256"]:
            raise ValueError(f"PE changed during inspection: {name}")
        files[name] = {"machine": "0x8664", "sha256": observed["sha256"], "imports": imports}
        local = []
        for dependency in imports:
            key = dependency.casefold()
            if key in available:
                local.append(available[key])
            elif key in SYSTEM_DLLS:
                system.add(key)
            else:
                raise ValueError(f"Unresolved PE dependency: {dependency} imported by {name}")
        local_edges[name] = sorted(set(local), key=str.casefold)
        local_by_key[name.casefold()] = local_edges[name]
    if any(root.casefold() not in available for root in PE_ROOTS):
        raise ValueError("Explicit PE root missing")
    pending = [root.casefold() for root in PE_ROOTS]
    retained = set()
    while pending:
        key = pending.pop()
        if key in retained:
            continue
        retained.add(key)
        pending.extend(dependency.casefold() for dependency in local_by_key.get(key, []))
    return {
        "status": "STATIC_IMPORTS_ONLY_DELAY_AND_DYNAMIC_LOADS_NOT_VERIFIED",
        "files": files,
        "localEdges": local_edges,
        "systemDependencies": sorted(system),
        "explicitRoots": list(PE_ROOTS),
        "localClosure": sorted((available[key] for key in retained), key=str.casefold),
        "outsideLocalClosure": sorted((name for name in pe_names if name.casefold() not in retained), key=str.casefold),
        "systemVersionCompatibility": "NOT_VERIFIED",
    }


def _shader_name(value: str) -> str:
    if not SHADER_NAME.fullmatch(value):
        raise ValueError(f"Invalid shader name: {value!r}")
    return value


def _raw_shaders(folder: Path) -> dict[str, object]:
    if folder.is_symlink() or not folder.is_dir():
        raise ValueError("Raw shader directory must be a non-symlink directory")
    entries = {}
    casefolded = set()
    for path in sorted(folder.iterdir(), key=lambda item: item.name):
        if path.is_symlink() or not path.is_file() or path.suffix != ".spv":
            raise ValueError("Raw shader directory must contain only regular .spv files")
        data = _regular_file(path)
        if len(data) < 20 or len(data) % 4 or data[:4] != SPIRV_MAGIC:
            raise ValueError(f"Invalid raw SPIR-V: {path.name}")
        name = _shader_name(path.stem)
        if name.casefold() in casefolded:
            raise ValueError(f"Ambiguous raw shader name: {name}")
        casefolded.add(name.casefold())
        entries[name] = {
            "bytes": len(data),
            "crc32": f"{zlib.crc32(data) & 0xffffffff:08x}",
            "sha256": _hash(data),
        }
    if not entries:
        raise ValueError("Empty raw shader directory")
    return entries


def _pack_shaders(data: bytes) -> dict[str, object]:
    if len(data) < 12 or data[:8] != b"DRMSPK01":
        raise ValueError("Invalid shader pack header")
    count = struct.unpack_from("<I", data, 8)[0]
    if not 0 < count <= 10000:
        raise ValueError("Invalid shader pack count")
    offset = 12
    entries = {}
    casefolded = set()
    for _ in range(count):
        if offset + 16 > len(data):
            raise ValueError("Truncated shader pack entry")
        name_size, raw_size, packed_size, crc = struct.unpack_from("<IIII", data, offset)
        offset += 16
        if not (0 < name_size <= 512 and 4 <= raw_size <= 16 * 1024 * 1024 and raw_size % 4 == 0 and 0 < packed_size <= 32 * 1024 * 1024):
            raise ValueError("Invalid shader pack bounds")
        if offset + name_size + packed_size > len(data):
            raise ValueError("Truncated shader pack payload")
        try:
            name = _shader_name(data[offset:offset + name_size].decode("ascii"))
        except UnicodeDecodeError as error:
            raise ValueError("Non-ASCII shader pack name") from error
        offset += name_size
        if name.casefold() in casefolded:
            raise ValueError(f"Duplicate shader pack entry: {name}")
        casefolded.add(name.casefold())
        entries[name] = {"bytes": raw_size, "crc32": f"{crc:08x}", "packedBytes": packed_size}
        offset += packed_size
    if offset != len(data):
        raise ValueError("Trailing shader pack data")
    return entries


def _loader_pack_report(identity: dict[str, object], assets: dict[str, object], raw_folder: Path, pack: bytes) -> dict[str, object]:
    raw = _raw_shaders(raw_folder)
    packed = _pack_shaders(pack)
    if set(raw) != set(packed):
        raise ValueError("Shader loader/pack inventory mismatch")
    for name in raw:
        for field in ("bytes", "crc32"):
            if raw[name][field] != packed[name][field]:
                raise ValueError(f"Shader loader/pack {field} mismatch: {name}")
    return {
        "status": "STATIC_METADATA_MATCH_DECODE_AND_LOADER_EXECUTION_NOT_RUN",
        "loaderAsset": "ggml-vulkan.dll",
        "loaderSha256": assets["ggml-vulkan.dll"]["sha256"],
        "loaderSourceSha256": identity["inputSha256"]["tools/engineering/drm-shader-loader.h"],
        "rawShaders": raw,
        "packEntries": packed,
        "checked": ["exact-names", "raw-bytes", "crc32", "pack-bounds", "no-trailing-data"],
        "notChecked": ["xpress-huff-decode", "registered-slot-identity", "vulkan-runtime", "loader-execution"],
    }


def inspect_candidate(source: Path, source_sha: str, folder: Path, raw_folder: Path) -> dict[str, object]:
    identity = source_identity(source, source_sha)
    assets = _exact_files(folder)
    pack = _regular_file(folder / "drm-shaders.pack")
    return {
        "schema": INSPECTION_SCHEMA,
        "status": "INSPECTION_ONLY_NOT_EXECUTED",
        "trust": "no-compile-no-execution-no-launch-permit",
        "identity": identity,
        "assets": assets,
        "pe": _pe_report(folder, assets),
        "loaderPack": _loader_pack_report(identity, assets, raw_folder, pack),
    }


def plan(source: Path, source_sha: str) -> dict[str, object]:
    identity = source_identity(source, source_sha)
    packages = _compile_packages(source)
    compile_inputs = {relative: _hash(_regular_file(source / relative)) for relative in COMPILE_SOURCE_FILES}
    return {
        "schema": SCHEMA,
        "planSchema": PLAN_SCHEMA,
        "status": "PLAN_ONLY_NOT_RUN",
        "executionAllowed": False,
        "identity": identity,
        "compileInputSha256": compile_inputs,
        "upstreamPackages": packages,
        "upstreamSourceFingerprint": "NOT_RUN_REQUIRES_ISOLATED_REGISTRY_COPY",
        "historicalRecipe": {
            "sourceSha": HISTORICAL_RECIPE_SHA,
            "workflow": ".github/workflows/desktop-candidate.yml",
            "acceptedPreviewReusedRuntime": True,
            "newCompileProof": False,
        },
        "runtimeAssets": list(RUNTIME),
        "maxRuntimeBytes": BUDGET,
        "coupling": "runtime-and-shader-must-be-built-as-one-compatible-group",
        "dependencyDag": {
            "edges": [
                {"before": "runtime", "after": "shader-pack"},
                {"before": "runtime", "after": "desktop"},
                {"before": "shader-pack", "after": "desktop"},
            ],
            "independentNode": "frontend",
            "coupledBuildGroup": ["runtime", "shader-pack"],
            "shaderOnlyRebuildAllowed": False,
        },
        "hermeticIsolation": {
            "source": "read-only-clean-checkout",
            "registry": "isolated-offline-copy",
            "exactlyOneUpstreamSourceDirectory": True,
            "writeScope": "isolated-directories-only",
            "network": "disabled",
            "symlinks": "rejected",
            "paths": ["<isolated-source-copy>", "<isolated-cargo-home>", "<isolated-target>", "<isolated-raw-spv>", "<isolated-output>", "<isolated-evidence>"],
        },
        "toolPins": {
            "pinned": dict(TOOLCHAIN),
            "requiredBeforeExecution": ["cmake", "ninja", "python", "msvc", "windowsSdk", "vulkanSdk"],
            "status": "INCOMPLETE_OWNER_PIN_REQUIRED",
        },
        "blockingGates": ["exact-tool-pins", "owner-approved-windows-compile", "independent-shader-decode", "loader-execution", "vulkan-acceptance"],
        "windowsEnvironment": {
            "LLAMA_BUILD_SHARED_LIBS": "1", "GGML_NATIVE": "OFF", "GGML_CCACHE": "OFF",
            "CMAKE_GENERATOR": "Ninja", "CMAKE_BUILD_PARALLEL_LEVEL": "1",
            "DRM_SHADER_RAW_DIR": "<isolated-absolute-path>",
            "CARGO_TARGET_DIR": "<isolated-absolute-path>",
            "CARGO_HOME": "<isolated-cargo-registry-copy>",
            "INCLUDE": "<isolated-loader-header-directory>;<inherited-include>",
            "CL": "<isolated-loader-header-argument> <inherited-cl>",
        },
        "preflight": [
            "verify-clean-source-sha-and-compile-input-hashes",
            "create-non-symlink-isolated-directories-outside-source",
            "copy-registry-offline-and-require-exactly-one-llama-cpp-sys-2-0.1.161",
            "fingerprint-isolated-upstream-source-and-verify-lock-checksum",
        ],
        "recipe": [
            ["python", "tools/engineering/shader_pack.py", "patch", "<isolated-llama-cpp-sys-2-0.1.161>"],
            ["cargo", "+1.100.1", "build", "--manifest-path", "tools/llama-native/Cargo.toml", "--release", "--locked", "--offline", "--features", "local-worker,vulkan", "--bin", "drm-stdio-local-worker"],
            ["python", "tools/engineering/shader_pack.py", "pack", "<isolated-raw-spv-directory>", "<isolated-output>/drm-shaders.pack"],
        ],
        "postBuild": [
            "stage-exact-runtime-and-reject-ambiguous-dll-copies",
            "run-windows-independent-shader-decoder",
            "run-static-pe-and-raw-spv-pack-inspection",
            "run-loader-execution-and-vulkan-acceptance-only-after-owner-approval",
        ],
        "verification": "Dry-run only; no compiler, packager, candidate binary, download or GPU command is executed",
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
    if assets.is_symlink() or not assets.is_dir():
        raise ValueError("Assets directory must be a non-symlink directory")
    present = {x.name for x in assets.iterdir()}
    for name, digest in expected.items():
        path = assets / name
        if name not in present:
            raise ValueError(f"Manifest entry missing from assets folder: {name}")
        data = _regular_file(path)
        if not data:
            raise ValueError(f"Empty asset: {name}")
        actual = _hash(data)
        if actual != digest:
            raise ValueError(f"SHA-256 mismatch vs release manifest: {name}")
    return expected


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    p = sub.add_parser("plan", help="Read-only Windows native recipe inspection; DOES NOT execute")
    s = sub.add_parser("seal-candidate", help="Integrity-only receipt; NEVER authorizes launch")
    v = sub.add_parser("verify-candidate", help="Compare receipt hashes; DOES NOT prove native compatibility")
    r = sub.add_parser("verify-release", help="Cross-check assets against one-click updater SHA256SUMS.txt")
    i = sub.add_parser("inspect-candidate", help="Static PE and raw-SPIR-V/pack inspection; DOES NOT execute binaries")
    r.add_argument("--assets", required=True, type=Path)
    r.add_argument("--sums", required=True, type=Path, help="Path to release SHA256SUMS.txt")
    for item in (p, s, i):
        item.add_argument("--source", required=True, type=Path)
    for item in (s, v, i):
        item.add_argument("--assets", required=True, type=Path)
    s.add_argument("--output", required=True, type=Path)
    v.add_argument("--receipt", required=True, type=Path)
    v.add_argument("--source", type=Path)
    i.add_argument("--raw-spv", required=True, type=Path)
    args = parser.parse_args(argv)
    try:
        if args.action == "plan":
            print(json.dumps(plan(args.source, _head(args.source)), sort_keys=True, indent=2))
        elif args.action == "seal-candidate":
            if args.output.parent.resolve() == args.assets.resolve() or args.output.parent.resolve() == args.source.resolve():
                raise ValueError("Place receipt outside source and runtime output directories")
            _atomic_json(args.output, make_candidate(args.source, _head(args.source), args.assets))
            print("CANDIDATE_UNVERIFIED: SHA receipt written, no native build/loader compatibility proof")
        elif args.action == "verify-candidate":
            receipt = json.loads(_regular_file(args.receipt))
            verify_candidate(receipt, args.assets, args.source)
            print("PASS integrity-only SHA receipt; native build and shader compatibility NOT VERIFIED")
        elif args.action == "verify-release":
            matched = verify_release(args.assets, args.sums)
            print(f"PASS release manifest: {len(matched)} assets match SHA256SUMS.txt")
        elif args.action == "inspect-candidate":
            report = inspect_candidate(args.source, _head(args.source), args.assets, args.raw_spv)
            print(json.dumps(report, sort_keys=True, indent=2))
        return 0
    except (OSError, ValueError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        parser.exit(1, f"Runtime/Shader contract FAIL: {error}\n")


if __name__ == "__main__":
    raise SystemExit(main())
