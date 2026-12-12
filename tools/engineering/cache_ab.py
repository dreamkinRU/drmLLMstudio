"""Same-runner cold/warm native benchmark, with no persistent target reuse."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

REQUIRED = ("ImageOS", "ImageVersion", "RUNNER_ARCH", "RUNNER_TEMP", "GGML_NATIVE", "LLAMA_BUILD_SHARED_LIBS", "CMAKE_BUILD_PARALLEL_LEVEL", "LIBCLANG_PATH")


def env_value(env, name):
    # Windows normalizes os.environ keys to uppercase; dict(os.environ) loses its
    # case-insensitive lookup behavior. Reject ambiguous aliases, never guess.
    values = {value for key, value in env.items() if key.casefold() == name.casefold()}
    if len(values) > 1:
        raise ValueError("Conflicting environment identity: " + name)
    return next(iter(values), "")


def require_identity(actual, expected):
    if not re.fullmatch(r"[a-f0-9]{40}", expected or "") or actual != expected:
        raise ValueError("Candidate checkout SHA mismatch")


def require_environment(env, mode):
    required = REQUIRED + (("GGML_CCACHE", "CMAKE_GENERATOR", "CL", "VULKAN_SDK") if mode == "vulkan" else ())
    missing = [key for key in required if not env_value(env, key)]
    if missing:
        raise ValueError("Missing environment identity: " + ", ".join(missing))
    if env_value(env, "RUNNER_ARCH") != "X64" or env_value(env, "GGML_NATIVE") != "OFF" or env_value(env, "LLAMA_BUILD_SHARED_LIBS") != "0":
        raise ValueError("Incompatible native build configuration")
    if mode == "vulkan" and env_value(env, "GGML_CCACHE") != "OFF":
        raise ValueError("Vulkan ccache must remain disabled")
    generator_keys = [key for key in env if key.casefold() == "cmake_generator"]
    if mode == "cpu" and generator_keys and not env_value(env, "CMAKE_GENERATOR"):
        raise ValueError("CPU CMAKE_GENERATOR must be unset or non-empty")
    if mode == "vulkan" and env_value(env, "CMAKE_GENERATOR") != "Ninja":
        raise ValueError("Vulkan CMAKE_GENERATOR must be Ninja")


def require_unchanged(before, after):
    if before != after:
        raise ValueError("Source, toolchain or environment changed between observations")


def fingerprint(root, sha, mode, env, launcher):
    require_environment(env, mode)
    actual = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True, encoding="utf-8").strip()
    require_identity(actual, sha)
    if subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=no"], cwd=root).strip():
        raise ValueError("Tracked checkout changed")
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", "tools/llama-native", ".github/ci/environment.json", "tools/engineering/cache_ab.py"], cwd=root).split(b"\0")
    paths = sorted(p.decode("utf-8") for p in tracked if p)
    if "tools/llama-native/Cargo.lock" not in paths or "tools/engineering/cache_ab.py" not in paths:
        raise ValueError("Required tracked source missing")
    digest = hashlib.sha256()
    for path in paths:
        payload = (root / path).read_bytes()
        digest.update(path.encode() + b"\0" + str(len(payload)).encode() + b"\0" + payload)
    versions = {name: subprocess.check_output(cmd, cwd=root, text=True, encoding="utf-8", errors="replace").strip()
                for name, cmd in (("rustc", ["rustc", "+1.100.1", "-Vv"]),
                                  ("cargo", ["cargo", "+1.100.1", "-V"]),
                                  ("cmake", ["cmake", "--version"]))}
    names = sorted(set(REQUIRED) | {"GGML_CCACHE", "CMAKE_GENERATOR", "CL", "VULKAN_SDK", "WindowsSDKVersion", "CARGO_TARGET_DIR"})
    result = {"sha": actual, "sources_sha256": digest.hexdigest(), "files": len(paths), "tools": versions,
              "environment": {key: env_value(env, key) for key in names}}
    if mode == "vulkan":
        if not launcher or not launcher.is_file():
            raise ValueError("Vulkan launcher missing")
        result["launcher_sha256"] = hashlib.sha256(launcher.read_bytes()).hexdigest()
    return result


def benchmark(root, sha, mode, output, launcher=None):
    report = {"schema": 1, "mode": mode, "expected_sha": sha, "status": "FAIL", "observations": []}
    try:
        with tempfile.TemporaryDirectory(prefix="drm-ab-", dir=os.environ["RUNNER_TEMP"]) as folder:
            env = dict(os.environ)
            env["CARGO_TARGET_DIR"] = str(Path(folder) / "target")
            command = (["cargo", "+1.100.1", "test", "--release", "--locked", "--offline", "--no-run"]
                       if mode == "cpu" else ["cmd.exe", "/d", "/c", str(launcher)])
            baseline = fingerprint(root, sha, mode, env, launcher)
            report["identity"], report["command"] = baseline, command
            for phase in ("cold", "warm"):
                require_unchanged(baseline, fingerprint(root, sha, mode, env, launcher))
                if phase == "cold" and Path(env["CARGO_TARGET_DIR"]).exists():
                    raise ValueError("Cold target unexpectedly exists")
                started = time.perf_counter_ns()
                code = subprocess.run(command, cwd=root / "tools/llama-native", env=env, check=False).returncode
                seconds = (time.perf_counter_ns() - started) / 1e9
                item = {"phase": phase, "seconds": seconds, "returncode": code}
                if mode == "vulkan" and code == 0:
                    exe = Path(env["CARGO_TARGET_DIR"]) / "release/examples/vulkan_probe.exe"
                    if not exe.is_file():
                        raise ValueError("Vulkan linker succeeded without executable")
                    item["executable_sha256"] = hashlib.sha256(exe.read_bytes()).hexdigest()
                report["observations"].append(item)
                if code:
                    raise RuntimeError(f"{phase} build failed: exit {code}")
                require_unchanged(baseline, fingerprint(root, sha, mode, env, launcher))
            report["status"] = "PASS"
            report["cold_over_warm"] = report["observations"][0]["seconds"] / max(report["observations"][1]["seconds"], 1e-9)
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        report["error"] = str(error)
    finally:
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps({"mode": mode, "status": report["status"], "observations": report["observations"], "error": report.get("error")}), flush=True)
    return 0 if report["status"] == "PASS" else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("cpu", "vulkan"), required=True)
    parser.add_argument("--expected-sha", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--vulkan-launcher", type=Path)
    args = parser.parse_args()
    if args.mode == "vulkan" and not args.vulkan_launcher:
        parser.error("--vulkan-launcher required")
    return benchmark(Path(__file__).resolve().parents[2], args.expected_sha, args.mode, args.output, args.vulkan_launcher)


if __name__ == "__main__":
    sys.exit(main())
