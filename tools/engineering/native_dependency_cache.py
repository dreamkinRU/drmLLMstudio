"""Experimental native dependency identity, quarantine copy, and cold/warm timing.

Never places restored binaries in Cargo targets. No production authorization.
"""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
import zipfile

from cache_identity import identity, digest
from collect_cache_identity import tree_hash, file_hash
from compiled_cache_transport import make_archive, inspect_archive, provenance, verify_provenance
from compiled_cache_experiment import validate_artifact

SHA = re.compile(r"[0-9a-f]{40}\Z")

def cargo_command(mode):
    cmd = ["cargo", "+1.100.1"]
    if mode == "cpu":
        return cmd + ["test", "--release", "--locked", "--offline", "--", "--test-threads=1"]
    if mode == "vulkan":
        return cmd + ["build", "--release", "--locked", "--offline", "--features",
                      "vulkan", "--example", "vulkan_probe"]
    raise ValueError("unsupported backend")

def differential(mode, cold, warm):
    if mode == "cpu" and (cold.get("test_counts") != warm.get("test_counts")
                          or not cold.get("test_counts") or max(cold["test_counts"]) < 2):
        raise ValueError("differential CPU test coverage mismatch")
    if mode == "vulkan" and (not cold.get("binary_sha256") or
                             cold["binary_sha256"] != warm.get("binary_sha256")):
        raise ValueError("differential Vulkan executable SHA256 mismatch")
    if mode not in ("cpu", "vulkan"):
        raise ValueError("unsupported backend")
    return {"status": "SAME_SHA_DIFFERENTIAL_PASS", "cache_authorized": False,
            "cross_revision_reuse_proven": False}

def upstream(native):
    raw = subprocess.check_output(
        ["cargo", "+1.100.1", "metadata", "--locked", "--offline",
         "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
        cwd=native, encoding="utf-8")
    packages = json.loads(raw)["packages"]
    matches = [p for p in packages if p["name"] == "llama-cpp-sys-2"
               and p["version"] == "0.1.161"
               and str(p.get("source")).startswith("registry+")]
    if len(matches) != 1:
        raise ValueError("pinned registry llama-cpp-sys-2 0.1.161 missing")
    root = Path(matches[0]["manifest_path"]).parent
    script = root / "build.rs"
    if not script.is_file() or not (root / "llama.cpp").is_dir():
        raise ValueError("upstream build.rs/llama.cpp missing")
    if "cmake" not in script.read_text(encoding="utf-8").lower():
        raise ValueError("CMake build not observed")
    return root, file_hash(script)

def resolve_windows_sdk(env):
    """Locate SDK ABI files from verified disk locations, never guess a version."""
    root = Path(env.get("WindowsSdkDir") or
                (Path(env["ProgramFiles(x86)"]) / "Windows Kits/10"))
    if not root.is_dir():
        raise ValueError("Windows SDK directory not found")
    explicit = (env.get("WindowsSDKVersion") or "").strip("\\/")
    versions = [explicit] if explicit else sorted(
        [p.name for p in (root / "Include").iterdir() if p.is_dir()], reverse=True)
    for version in versions:
        header = root / "Include" / version / "um/windows.h"
        kernel = root / "Lib" / version / "um/x64/kernel32.lib"
        if header.is_file() and kernel.is_file():
            return root, version, header, kernel, bool(explicit)
    raise ValueError("no complete Windows SDK headers and linker inputs")

def fingerprint(native, mode, sha, env):
    if env.get("GGML_CCACHE") != "OFF" or env.get("GGML_NATIVE") != "OFF":
        raise ValueError("GGML_CCACHE/GGML_NATIVE must stay OFF")
    if not SHA.fullmatch(sha) or env.get("CANDIDATE_SHA") != sha:
        raise ValueError("checkout provenance mismatch")
    import platform
    if os.name != "nt" or platform.machine().lower() not in ("amd64", "x86_64"):
        raise ValueError("Windows x64 runner required")
    # GitHub custom Windows images can omit ImageVersion; never elevate this
    # observation to trusted cross-revision cache compatibility.
    crate, script_sha = upstream(native)
    sdk, version, header, kernel, sdk_observed = resolve_windows_sdk(env)
    clang = Path(env["LIBCLANG_PATH"]) / "libclang.dll"
    if not all(p.is_file() for p in (header, kernel, clang)):
        raise ValueError("missing ABI-critical SDK/libclang input")
    vswhere = Path(env["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    vs = subprocess.check_output([str(vswhere), "-latest", "-products", "*",
          "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
          "-property", "installationPath"], encoding="utf-8").strip()
    compilers = sorted((Path(vs) / "VC/Tools/MSVC").glob("*/bin/Hostx64/x64/cl.exe"))
    if not compilers or not compilers[-1].with_name("link.exe").is_file():
        raise ValueError("MSVC cl/link not found")
    compiler = compilers[-1]
    vk = "not-used"
    if mode == "vulkan":
        vk_header = Path(env["VULKAN_SDK"]) / "Include/vulkan/vulkan.h"
        if not vk_header.is_file():
            raise ValueError("Vulkan SDK header missing")
        vk = file_hash(vk_header)
    flags = {k: v for k, v in env.items()
             if k.upper().startswith(("CARGO_", "CMAKE_", "GGML_", "LLAMA_", "RUST", "VULKAN_"))
             and not any(s in k.upper() for s in ("TOKEN", "PASSWORD", "SECRET", "CREDENTIAL"))}
    flags.update({k: env.get(k, "") for k in ("CL", "_CL_", "CFLAGS", "CXXFLAGS",
                                             "LDFLAGS", "INCLUDE", "LIB", "LIBPATH")})
    proc = lambda *a: subprocess.check_output(a, encoding="utf-8").strip()
    inputs = {
        "rustc": proc("rustc", "+1.100.1", "-Vv"),
        "cargo": proc("cargo", "+1.100.1", "-V"),
        "msvc": digest([file_hash(compiler), file_hash(compiler.with_name("link.exe"))]),
        "sdk": digest([version, file_hash(header), file_hash(kernel), vk,
                       "ENV" if sdk_observed else "DISCOVERED-UNTRUSTED"]),
        "cmake": proc("cmake", "--version"),
        "generator": env.get("CMAKE_GENERATOR") or "unset",
        "libclang": file_hash(clang),
        "image": (env.get("ImageOS") or platform.system()) + "/" +
                 (env.get("ImageVersion") or "UNVERIFIED-IMAGE") + "/" + platform.version(),
        "target": "x86_64-pc-windows-msvc",
        "flags": digest(flags),
        "features": json.dumps(["vulkan"] if mode == "vulkan" else []),
        "lock_sha256": file_hash(native / "Cargo.lock"),
        "dependency_sources_sha256": tree_hash(crate, workers=4),
        "build_inputs_sha256": digest([file_hash(native / "Cargo.toml"),
                                      file_hash(native / "Cargo.lock"), script_sha]),
    }
    return identity(mode, sha, inputs), script_sha

def validate_bundle(manifest, record, archive, mode, sha, run_id):
    check = validate_artifact(manifest, archive, expected_source_sha=sha,
                              expected_mode=mode)
    origin = verify_provenance(record, manifest, run_id=run_id, source_sha=sha)
    return {**check, **origin, "archive": inspect_archive(archive)}

def quarantine(target, destination, mode, sha, run_id):
    release = target / "release"
    # Proven by quarantined GitHub artifact 16584764424: build/<crate>/<hash>/out.
    paths = sorted(set(release.glob("build/llama-cpp-sys-2/*/out/**/*.lib"))
                   | set(release.glob("build/llama-cpp-sys-2/*/out/**/*.a"))
                   | set(release.glob("build/llama-cpp-sys-2/*/out/**/*.rlib")))
    if not paths or any(p.is_symlink() or not p.is_file() for p in paths):
        raise ValueError("no safe native outputs")
    if destination.exists() or destination.resolve().is_relative_to(target.resolve()):
        raise ValueError("non-isolated quarantine")
    stage = destination / "stage"
    stage.mkdir(parents=True)
    originals = {}
    for p in paths:
        rel = p.relative_to(target)
        dst = stage / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(p, dst)
        originals[rel.as_posix()] = file_hash(p)
    archive = destination / "native.zip"
    manifest = make_archive(stage, archive, sha, mode)
    record = provenance(sha, manifest["artifact_sha256"], run_id, "source")
    result = validate_bundle(manifest, record, archive, mode, sha, run_id)
    quarantine_only = destination / "inspected-not-executable"
    quarantine_only.mkdir()
    with zipfile.ZipFile(archive) as z:
        for member in z.infolist():
            dst = quarantine_only / member.filename
            dst.parent.mkdir(parents=True, exist_ok=True)
            with z.open(member) as source, dst.open("xb") as output:
                shutil.copyfileobj(source, output)
    copied = {p.relative_to(quarantine_only).as_posix(): file_hash(p)
              for p in quarantine_only.rglob("*") if p.is_file()}
    if copied != originals:
        raise ValueError("quarantine copy differs from original")
    return {**result, "verified_files": len(copied),
            "quarantine_only": True, "production_restore_authorized": False}

def timed_build(mode, native, target, env, log):
    begin = time.perf_counter()
    with log.open("w", encoding="utf-8") as output:
        status = subprocess.run(cargo_command(mode), cwd=native, env=env,
                                stdout=output, stderr=subprocess.STDOUT).returncode
    seconds = time.perf_counter() - begin
    if status:
        raise ValueError("Cargo failure: " + str(status))
    if mode == "cpu":
        counts = [int(x) for x in re.findall(
            r"test result: ok\. (\d+) passed;",
            log.read_text(encoding="utf-8", errors="replace"))]
        if not counts or max(counts) < 2:
            raise ValueError("CPU tests not observed")
        outcome = {"test_counts": counts}
    else:
        binary = target / "release/examples/vulkan_probe.exe"
        if not binary.is_file():
            raise ValueError("Vulkan binary not linked")
        outcome = {"binary_sha256": file_hash(binary), "gpu_executed": False}
    return seconds, outcome

def live_environment():
    return os.environ


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("cpu", "vulkan"), required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root,
                                  encoding="utf-8").strip()
    # os._Environ preserves case-insensitive lookup on Windows; dict() does not.
    env = live_environment()
    target = Path(env["RUNNER_TEMP"]) / ("ndc-cold-" + args.mode)
    quarantine_dir = Path(env["RUNNER_TEMP"]) / ("ndc-quarantine-" + args.mode)
    if target.exists() or quarantine_dir.exists():
        raise ValueError("non-fresh test paths")
    native = root / "tools/llama-native"
    compat, build_rs = fingerprint(native, args.mode, sha, env)
    target.mkdir()
    env["CARGO_TARGET_DIR"] = str(target)
    cold_sec, cold = timed_build(args.mode, native, target, env, target / "cold.log")
    checked = quarantine(target, quarantine_dir, args.mode, sha, env["GITHUB_RUN_ID"])
    warm_sec, warm = timed_build(args.mode, native, target, env, target / "warm.log")
    diff = differential(args.mode, cold, warm)
    output = {"schema": 1, "status": "SAME_SHA_QUARANTINE_ONLY", "source_sha": sha,
              "mode": args.mode, "run_id": env["GITHUB_RUN_ID"],
              "run_attempt": env["GITHUB_RUN_ATTEMPT"],
              "build_rs_sha256": build_rs, "identity": compat,
              "cold_seconds": cold_sec, "warm_seconds": warm_sec,
              "cold": cold, "warm": warm, "differential": diff,
              "quarantine": checked, "cross_revision_reuse_proven": False,
              "production_cache_authorized": False, "tests_must_run": True}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(output, sort_keys=True, indent=2) + "\n",
                           encoding="utf-8")
    print(json.dumps({"mode": args.mode, "cold_seconds": cold_sec,
                      "warm_seconds": warm_sec, "differential": diff,
                      "quarantine_files": checked["verified_files"]}), flush=True)

if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print("FAIL CLOSED: " + str(error), file=sys.stderr)
        raise SystemExit(1)
