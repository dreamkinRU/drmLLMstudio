#!/usr/bin/env python3
"""Изолированная сборка экспериментального Runtime+Shader. Не издатель релизов."""
from __future__ import annotations

import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import time
import tomllib

sys.dont_write_bytecode = True
import hermetic_evidence as hermetic
import runtime_shader_contract as contract
import shader_pack
import verify_locks
import verify_shader_artifact

BRANCH = "engineering/runtime-shader-candidate-354-owner-retry3"
RUST = "1.100.1"
TARGET = "x86_64-pc-windows-msvc"
SDK_VERSION = "1.4.363.1"
SDK_ARCHIVE_SHA = "c02932bd9a968b22d404536108adaacac908c081cd6b0113f5bfefc523dd0a6a"
LOCK = "tools/llama-native/Cargo.lock"
MANIFEST = "tools/llama-native/Cargo.toml"
EXPECTED_INPUTS = ("tools/llama-native", "crates", "tools/engineering/shader_pack.py",
                   "tools/engineering/drm-shader-loader.h", "tools/engineering/verify_shader_artifact.py",
                   "tools/engineering/runtime_shader_contract.py", "tools/engineering/build_runtime_shader_candidate.py")
SCHEMA = "drm.runtime-shader-source-build.v1"
DLLS = tuple(name for name in contract.RUNTIME if name.lower().endswith(".dll"))


def require(value, message):
    if not value:
        raise ValueError(message)


def linked(path):
    return path.is_symlink() or getattr(path, "is_junction", lambda: False)()


def digest(path):
    require(path.is_file() and not linked(path), f"Invalid regular file: {path}")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def json_digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode()).hexdigest()


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    require(not path.exists() and not linked(path), f"Evidence already exists: {path}")
    # Atomic publication of each individual evidence file; the completion
    # manifest is created only after all applicable checks succeed.
    contract._atomic_json(path, value)


def command(args, *, cwd, env=None, capture=False, check=True):
    print("RUN", subprocess.list2cmdline([str(x) for x in args]), flush=True)
    result = subprocess.run([str(x) for x in args], cwd=cwd, env=env, check=check,
                            stdout=subprocess.PIPE if capture else None,
                            stderr=subprocess.STDOUT if capture else None,
                            text=True, encoding="utf-8", errors="replace")
    if capture:
        return (result.stdout or "").strip()
    return result.returncode


def guard(source, root, expected, phase):
    require(os.name == "nt" and os.environ.get("GITHUB_ACTIONS") == "true"
            and os.environ.get("RUNNER_ARCH") == "X64"
            and os.environ.get("GITHUB_REPOSITORY") == "dreamkinRU/drmLLMstudio"
            and os.environ.get("GITHUB_EVENT_NAME") == "pull_request"
            and os.environ.get("GITHUB_HEAD_REF") == BRANCH
            and os.environ.get("GITHUB_RUN_ATTEMPT") == "1"
            and os.environ.get("GITHUB_ACTOR", "").lower() == "dreamkinru"
            and os.environ.get("GITHUB_TRIGGERING_ACTOR", "").lower() == "dreamkinru",
            "Only the owner-approved first hosted Windows candidate on the dedicated branch")
    require(re.fullmatch(r"[a-f0-9]{40}", expected), "Expected full source SHA")
    require(not linked(source) and not linked(root), "Linked source/output directory")
    source, root = source.resolve(), root.resolve()
    temp = Path(os.environ["RUNNER_TEMP"]).resolve()
    require(root.is_relative_to(temp) and root != temp and not root.is_relative_to(source)
            and not source.is_relative_to(root), "Candidate directories must be isolated under RUNNER_TEMP")
    require(command(["git", "rev-parse", "HEAD"], cwd=source, capture=True) == expected,
            "Checkout SHA differs from authorized PR head")
    require(command(["git", "status", "--porcelain", "--untracked-files=all"], cwd=source, capture=True) == "",
            "Source checkout is not clean")
    require((phase == "prepare" and not root.exists()) or (phase == "compile" and root.is_dir()),
            "Use a fresh candidate directory, then compile it exactly once")
    return source, root


def tree_records(root):
    require(root.is_dir() and not linked(root), f"Invalid directory: {root}")
    result = {}
    for folder, dirs, names in os.walk(root, followlinks=False):
        head = Path(folder)
        for name in dirs:
            require(not linked(head / name), f"Linked directory: {head / name}")
        for name in names:
            path = head / name
            result[path.relative_to(root).as_posix()] = digest(path)
    return dict(sorted(result.items()))


def patch_verified_vendor(crate):
    """Только три заранее определённых файла; Cargo lock/package digest не меняются."""
    clean = tree_records(crate)
    manifest_path = crate / ".cargo-checksum.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    require(isinstance(manifest.get("files"), dict) and re.fullmatch(r"[a-f0-9]{64}", manifest.get("package", "")),
            "Invalid verified vendor checksum manifest")
    gen = list(crate.rglob("vulkan-shaders-gen.cpp"))
    backend = list(crate.rglob("ggml-vulkan.cpp"))
    require(len(gen) == len(backend) == 1, "Ambiguous upstream shader patch locations")
    header = backend[0].parent / "drm-shader-loader.h"
    require(not header.exists(), "Vendor was already patched")
    changed = {p.relative_to(crate).as_posix() for p in (gen[0], backend[0], header)}
    for path in changed - {header.relative_to(crate).as_posix()}:
        require(manifest["files"].get(path) == clean.get(path), f"Vendor checksum mismatch: {path}")
    shader_pack.patch(crate)
    patched = tree_records(crate)
    actual = {key for key in clean.keys() | patched.keys() if clean.get(key) != patched.get(key)}
    require(actual == changed, f"Unexpected changes in vendor patch: {sorted(actual ^ changed)}")
    # Cargo vendor checks every file against this table. Only the exact three
    # authorized patch results are re-sealed; original .crate checksum remains.
    for path in sorted(changed):
        manifest["files"][path] = patched[path]
    manifest_path.write_text(json.dumps(manifest, sort_keys=True, separators=(",", ":")), encoding="utf-8")
    final = tree_records(crate)
    require({k for k in clean.keys() | final.keys() if clean.get(k) != final.get(k)}
            == changed | {".cargo-checksum.json"}, "Unexpected vendor mutation")
    return {"packageChecksum": manifest["package"], "beforeTreeSha256": json_digest(clean),
            "afterTreeSha256": json_digest(final), "changes": {k: {"before": clean.get(k), "after": final[k]}
                                                            for k in sorted(changed | {".cargo-checksum.json"})},
            "headerDirectory": header.parent.relative_to(crate).as_posix()}


def require_host(verbose):
    hosts = [line.strip() for line in verbose.splitlines() if line.startswith("host:")]
    require(hosts == [f"host: {TARGET}"], f"Expected native Rust host {TARGET}, got {hosts}")


def native_args(cargo):
    # The host is checked by actual_rust. An explicit identical --target adds
    # 23 characters to every nested CMake scratch path (C1041, run 52737413193).
    return [cargo, "build", "--manifest-path", MANIFEST, "--release", "--locked", "--offline",
            "--features", "local-worker,vulkan", "--bin", "drm-stdio-local-worker"]


def actual_rust(source):
    rustup = shutil.which("rustup")
    require(rustup, "Pinned rustup toolchain unavailable")
    cargo = Path(command([rustup, "which", "--toolchain", RUST, "cargo"], cwd=source, capture=True)).resolve()
    rustc = Path(command([rustup, "which", "--toolchain", RUST, "rustc"], cwd=source, capture=True)).resolve()
    require(cargo.is_file() and rustc.is_file(), "Pinned Rust executables unavailable")
    require(command([cargo, "--version"], cwd=source, capture=True).split()[1] == RUST
            and command([rustc, "--version"], cwd=source, capture=True).split()[1] == RUST,
            "Rust version does not match pin")
    require_host(command([rustc, "-vV"], cwd=source, capture=True))
    return cargo, rustc


def source_copy(source, root):
    archive = root / "source.tar"
    command(["git", "archive", "--format=tar", "-o", archive, "HEAD"], cwd=source)
    copy = root / "source"
    copy.mkdir()
    with tarfile.open(archive, "r") as bundle:
        for member in bundle.getmembers():
            require(member.isfile() or member.isdir(), f"Linked/special input: {member.name}")
        bundle.extractall(copy, filter="data")
    return copy


def cargo_env(root, rustc):
    env = os.environ.copy()
    # Do not inherit compiler wrappers or unreviewed host Cargo flags.
    for key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
                "CARGO_BUILD_TARGET", "CMAKE_TOOLCHAIN_FILE", "CMAKE_PREFIX_PATH", "CC", "CXX", "CFLAGS", "CXXFLAGS"):
        env.pop(key, None)
    env.update(CARGO_HOME=str(root / "cargo"), CARGO_TARGET_DIR=str(root / "t"), RUSTC=str(rustc),
               CARGO_NET_OFFLINE="false", PYTHONDONTWRITEBYTECODE="1")
    return env


def prepare(source, root, expected):
    root.mkdir()
    evidence = root / "evidence"
    evidence.mkdir()
    original_plan = contract.plan(source, expected)
    write_json(evidence / "plan.json", original_plan)
    isolated = source_copy(source, root)
    require(contract.plan(isolated, expected) == original_plan, "Isolated source differs from checkout")
    cargo, rustc = actual_rust(source)
    env = cargo_env(root, rustc)
    home, vendor, archives = [root / n for n in ("cargo", "vendor", "archives")]
    home.mkdir()
    archives.mkdir()
    # Existing shared downloads are read-only inputs. Copy only archive/index
    # data, never shared extracted source, config or compiled output.
    previous = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry"
    dest = home / "registry"
    dest.mkdir()
    index = previous / "index"
    if index.is_dir():
        shutil.copytree(index, dest / "index", symlinks=True)
    wanted = {f"{p['name']}-{p['version']}.crate" for p in tomllib.loads((isolated / LOCK).read_text())["package"]
              if p.get("source", "").startswith("registry+")}
    if (previous / "cache").is_dir():
        for path in (previous / "cache").glob("index.crates.io-*/*.crate"):
            if path.name in wanted:
                require(not linked(path) and not linked(path.parent), "Linked cached archive")
                target = dest / "cache" / path.parent.name / path.name
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, target)
    if (dest / "index").exists():
        # Reject any copied index junction/symlink before Cargo can use it.
        for folder, dirs, files in os.walk(dest / "index", followlinks=False):
            for name in dirs + files:
                require(not linked(Path(folder) / name), "Linked Cargo index entry")
    args = [cargo, "vendor", "--manifest-path", MANIFEST, "--locked", "--versioned-dirs"]
    # Fetch all locked packages; network allowed only in this preparation phase.
    fetch = [cargo, "fetch", "--manifest-path", MANIFEST, "--locked"]
    if command([*fetch, "--offline"], cwd=isolated, env=env, check=False) != 0:
        command(fetch, cwd=isolated, env=env)
    command([*args, "--offline", vendor], cwd=isolated, env=env)
    write_json(evidence / "vendor-prepare.json", hermetic.prepare(home, vendor, archives))
    verified = verify_locks.verify([isolated / LOCK], vendor, archives)
    write_json(evidence / "verify-locks.json", verified)
    crate = vendor / f"{contract.UPSTREAM_CRATE}-{contract.UPSTREAM_VERSION}"
    patch = patch_verified_vendor(crate)
    require(patch["packageChecksum"] == original_plan["upstreamPackages"][contract.UPSTREAM_CRATE]["checksum"],
            "Patched package differs from the lock")
    write_json(evidence / "patch.json", patch)
    require(contract.plan(isolated, expected) == original_plan, "Preparation changed tracked build inputs")
    git_inputs = command(["git", "ls-tree", "-r", "--full-tree", "HEAD", "--", *EXPECTED_INPUTS],
                         cwd=source, capture=True)
    require(isinstance(git_inputs, str) and git_inputs, "Missing native input tree")
    write_json(evidence / "prepared.json", {"sourceSha": expected,
               "nativeInputTreeSha256": hashlib.sha256(git_inputs.encode()).hexdigest(),
               "sourceTreeSha256": json_digest(tree_records(isolated)),
               "vendorTreeSha256": json_digest(tree_records(vendor)),
               "cargoConfigSha256": digest(home / "config.toml")})


def windows_tool_identity(env):
    # Windows os.environ uppercases its keys; dict(os.environ) / copy() no
    # longer provides Windows' case-insensitive lookup semantics.
    normalized = {key.upper(): value for key, value in env.items()}
    keys = ("VCTOOLSVERSION", "WINDOWSSDKVERSION", "VSCMD_ARG_TGT_ARCH",
            "IMAGEOS", "IMAGEVERSION")
    missing = [key for key in keys if not normalized.get(key, "").strip()]
    require(not missing, "Missing Windows tool environment: " + ", ".join(missing))
    require(normalized["VSCMD_ARG_TGT_ARCH"].casefold() in {"x64", "amd64"},
            "Invalid VSCMD_ARG_TGT_ARCH: expected x64/amd64")
    return {"runner": f"{normalized['IMAGEOS']}-{normalized['IMAGEVERSION']}",
            "msvc": normalized["VCTOOLSVERSION"],
            "windowsSdk": normalized["WINDOWSSDKVERSION"]}


def record_tools(source, root, env):
    identity = windows_tool_identity(env)
    cargo, rustc = actual_rust(source)
    sdk = Path(env.get("VULKAN_SDK", ""))
    require(sdk.is_dir() and sdk.name == f"drm-vulkan-sdk-{SDK_VERSION}", "Wrong pinned Vulkan SDK")
    archive = Path(os.environ["RUNNER_TEMP"]) / "drm-sdk-download" / f"vulkansdk-windows-X64-{SDK_VERSION}.exe"
    require(digest(archive) == SDK_ARCHIVE_SHA, "Vulkan SDK archive digest mismatch")
    paths = {"cargo": cargo, "rustc": rustc, "python": Path(sys.executable),
             "libclang": Path(env["LIBCLANG_PATH"]) / "libclang.dll",
             "glslc": sdk / "Bin" / "glslc.exe", "vulkanHeader": sdk / "Include" / "vulkan" / "vulkan_core.h",
             "vulkanLib": sdk / "Lib" / "vulkan-1.lib"}
    for name in ("cl", "link", "cmake", "ninja"):
        found = shutil.which(name, path=env["PATH"])
        require(found, f"Missing required native tool: {name}")
        paths[name] = Path(found)
    versions = {name: command([paths[name], "--version"], cwd=source, env=env, capture=True)
                for name in ("cargo", "rustc", "python", "cmake", "ninja", "glslc")}
    return {**identity, "vulkanSdk": SDK_VERSION, "vulkanArchiveSha256": SDK_ARCHIVE_SHA,
            "versions": versions, "files": {name: {"path": str(path.resolve()), "sha256": digest(path)}
                                               for name, path in paths.items()}}


def verify_tools(tools):
    for name, spec in tools["files"].items():
        require(digest(Path(spec["path"])) == spec["sha256"], f"Tool bytes changed: {name}")


@contextlib.contextmanager
def offline_firewall(root, tools, env):
    rule = "DRM-RuntimeShader-" + os.environ["GITHUB_RUN_ID"] + "-" + os.environ["GITHUB_RUN_ATTEMPT"]
    executables = [item["path"] for item in tools["files"].values() if item["path"].lower().endswith(".exe")]
    evidence = root / "evidence"
    firewall_input = root / "firewall.json"
    write_json(firewall_input, {"rule": rule, "executables": executables})
    control_env = os.environ | {"DBM_FIREWALL_INPUT": str(firewall_input)}
    # Scope the block to exact tool binaries. Never block runner heartbeat.
    prefix = "$ErrorActionPreference='Stop'; $p=Get-Content -Raw -LiteralPath $env:DBM_FIREWALL_INPUT | ConvertFrom-Json; "
    def powershell(code):
        command(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", prefix + code],
                cwd=root, env=control_env)
    powershell("if(@(Get-NetFirewallRule -DisplayName $p.rule -ErrorAction SilentlyContinue).Count){throw 'Rule exists'}")
    try:
        powershell("foreach($e in $p.executables){New-NetFirewallRule -DisplayName $p.rule -Direction Outbound -Action Block -Enabled True -Profile Any -Program $e | Out-Null}; "
                   "$r=@(Get-NetFirewallRule -DisplayName $p.rule); if($r.Count -ne $p.executables.Count -or @($r | Where-Object {$_.Action -ne 'Block' -or $_.Direction -ne 'Outbound' -or $_.Enabled -ne 'True'}).Count){throw 'Firewall validation failed'}")
        yield
    finally:
        powershell("Get-NetFirewallRule -DisplayName $p.rule -ErrorAction SilentlyContinue | Remove-NetFirewallRule; if(@(Get-NetFirewallRule -DisplayName $p.rule -ErrorAction SilentlyContinue).Count){throw 'Firewall cleanup failed'}")
    write_json(evidence / "network.json", {"status": "PASS_TOOL_EXECUTABLE_RULES_REMOVED",
              "blockedPrograms": executables, "cargoOffline": env["CARGO_NET_OFFLINE"],
              "scope": "exact executables and discard proxies; not whole-host network isolation"})


def stage_assets(target, assets):
    release = target / "release"
    assets.mkdir()
    worker = release / "drm-stdio-local-worker.exe"
    require(worker.is_file() and not linked(worker), "Fresh worker output missing")
    shutil.copyfile(worker, assets / worker.name)
    groups = {}
    for path in (release / "build").rglob("*.dll"):
        if re.fullmatch(r"(llama|ggml)([-_].*)?\.dll", path.name, re.IGNORECASE):
            groups.setdefault(path.name.lower(), []).append(path)
    require(set(groups) == {name.lower() for name in DLLS}, f"Runtime DLL inventory differs: {sorted(groups)}")
    for name in DLLS:
        files = groups[name.lower()]
        require(len({digest(path) for path in files}) == 1, f"Ambiguous byte-distinct DLL: {name}")
        shutil.copyfile(files[0], assets / name)


def compile_candidate(source, root, expected):
    evidence, isolated, vendor = root / "evidence", root / "source", root / "vendor"
    prepared = json.loads((evidence / "prepared.json").read_text())
    plan = json.loads((evidence / "plan.json").read_text())
    patch = json.loads((evidence / "patch.json").read_text())
    require(prepared["sourceSha"] == expected and contract.plan(source, expected) == plan,
            "Wrong prepared source")
    require(prepared["sourceTreeSha256"] == json_digest(tree_records(isolated))
            and prepared["vendorTreeSha256"] == json_digest(tree_records(vendor))
            and prepared["cargoConfigSha256"] == digest(root / "cargo" / "config.toml"),
            "Prepared inputs changed before compile")
    require(not (root / "t").exists() and not (root / "assets").exists(), "Not a fresh compilation")
    cargo, rustc = actual_rust(source)
    env = cargo_env(root, rustc)
    crate = vendor / f"{contract.UPSTREAM_CRATE}-{contract.UPSTREAM_VERSION}"
    header = crate / patch["headerDirectory"]
    require((header / "drm-shader-loader.h").is_file(), "Patched loader missing")
    raw = root / "raw"
    raw.mkdir()
    sdk = env["VULKAN_SDK"]
    env.update(LLAMA_BUILD_SHARED_LIBS="1", GGML_CCACHE="OFF", GGML_NATIVE="OFF",
               CMAKE_GENERATOR="Ninja", CMAKE_BUILD_PARALLEL_LEVEL="1",
               CARGO_NET_OFFLINE="true", DRM_SHADER_RAW_DIR=str(raw),
               CMAKE_PREFIX_PATH=sdk, INCLUDE=str(header) + ";" + env.get("INCLUDE", ""),
               CL=f'/I"{header}" /FS', HTTP_PROXY="http://127.0.0.1:9", HTTPS_PROXY="http://127.0.0.1:9",
               ALL_PROXY="http://127.0.0.1:9", NO_PROXY="127.0.0.1,localhost")
    tools = record_tools(source, root, env)
    write_json(evidence / "tool-lock.json", tools)
    verify_tools(tools)
    args = native_args(cargo)
    start = time.monotonic()
    with offline_firewall(root, tools, env):
        command(args, cwd=isolated, env=env)
    compile_ms = int((time.monotonic() - start) * 1000)
    verify_tools(tools)
    require(prepared["sourceTreeSha256"] == json_digest(tree_records(isolated))
            and prepared["vendorTreeSha256"] == json_digest(tree_records(vendor)), "Compile changed source/vendor inputs")
    assets = root / "assets"
    stage_assets(root / "t", assets)
    shader_pack.pack(raw, assets / "drm-shaders.pack")
    # Keep a cheap, quarantined post-compile checkpoint even if PE/pack verification fails.
    # This is never a candidate receipt and cannot authorize execution or publication.
    staged = {p.name: {"bytes": p.stat().st_size, "sha256": digest(p)}
              for p in sorted(assets.iterdir()) if p.is_file() and not linked(p)}
    write_json(evidence / "compile-only-quarantined.json", {
        "sourceSha": expected, "compileMs": compile_ms, "status": "COMPILED_AND_STAGED_NOT_VERIFIED",
        "assets": staged, "rawShaders": {p.name: digest(p) for p in sorted(raw.glob("*.spv"))},
        "launchAuthorized": False, "publicationAuthorized": False})
    receipt = contract.make_candidate(source, expected, assets)
    contract.verify_candidate(receipt, assets, source)
    inspection = contract.inspect_candidate(source, expected, assets, raw)
    pack = (assets / "drm-shaders.pack").read_bytes()
    decoded = verify_shader_artifact.verify(pack)
    expected_raw = {path.stem: digest(path) for path in raw.glob("*.spv")}
    require(decoded == expected_raw and decoded, "Independent decoder differs from generated raw shaders")
    for bad in (b"BADMAGIC" + pack[8:], pack[:-1], pack + b"x", pack[:24] + bytes([pack[24] ^ 1]) + pack[25:]):
        try:
            verify_shader_artifact.verify(bad)
        except ValueError:
            continue
        raise ValueError("Corruption accepted by independent decoder")
    write_json(evidence / "integrity-candidate.json", receipt)
    write_json(evidence / "static-inspection.json", inspection)
    write_json(evidence / "decoded-shaders.json", decoded)
    require(command(["git", "status", "--porcelain", "--untracked-files=all"], cwd=source, capture=True) == "",
            "Original checkout changed")
    result = {"schema": SCHEMA, "status": "PASS_COMPILE_PACK_DECODER_ONLY", "sourceSha": expected,
              "nativeInputTreeSha256": prepared["nativeInputTreeSha256"], "compileMs": compile_ms,
              "toolLockSha256": digest(evidence / "tool-lock.json"), "patchSha256": digest(evidence / "patch.json"),
              "candidateReceiptSha256": digest(evidence / "integrity-candidate.json"),
              "staticInspectionSha256": digest(evidence / "static-inspection.json"),
              "decodedShaderSha256": digest(evidence / "decoded-shaders.json"),
              "assets": receipt["assets"], "shaderCount": len(decoded), "compatibility": "CANDIDATE_UNVERIFIED",
              "loaderDllExecution": "NOT RUN", "vulkanGpuAcceptance": "NOT RUN", "launchAuthorized": False,
              "networkScope": "Cargo offline, tool-specific firewall and discard proxies",
              "coupledBuildGroup": ["runtime", "shader-pack"], "independentFrom": ["frontend", "desktop"],
              "cachePolicy": "new native compilation; existing accepted caches untouched"}
    write_json(evidence / "source-build.json", result)
    print(json.dumps(result, indent=2, ensure_ascii=False))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=["prepare", "compile"])
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--expected-sha", required=True)
    args = parser.parse_args()
    source, root = guard(args.source, args.root, args.expected_sha, args.phase)
    (prepare if args.phase == "prepare" else compile_candidate)(source, root, args.expected_sha)


if __name__ == "__main__":
    main()

