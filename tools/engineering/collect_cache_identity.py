"""Observe Windows native build inputs; no compiled-cache authorization."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor
from cache_identity import identity, digest

def run(*args, cwd=None):
    return subprocess.check_output(args, cwd=cwd, text=True, encoding="utf-8", errors="replace").strip()

def file_hash(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024*1024), b""):
            h.update(chunk)
    return h.hexdigest()

def tree_hash(root, workers=1):
    entries = []
    for path in sorted(root.rglob("*")):
        if path.is_symlink():
            raise ValueError("unexpected symlink in dependency source")
        if path.is_file():
            entries.append(path)
    if not entries:
        raise ValueError("empty source tree")
    def entry(path):
        return (path.relative_to(root).as_posix(), file_hash(path))
    if workers == 1:
        return digest([entry(path) for path in entries])
    with ThreadPoolExecutor(max_workers=workers) as pool:
        return digest(list(pool.map(entry, entries)))

def sdk_ab(root, reverse=False):
    samples = []
    expected = None
    for workers in ((4, 1, 1, 4) if reverse else (1, 4, 4, 1)):
        start = time.perf_counter()
        observed = tree_hash(root, workers=workers)
        elapsed = time.perf_counter() - start
        if expected is None:
            expected = observed
        if observed != expected:
            raise ValueError("SDK digest changed during A/B")
        samples.append({"workers": workers, "seconds": elapsed})
    return expected, samples

def require_clean(root):
    status = run("git", "status", "--porcelain", "--untracked-files=all", cwd=root)
    if status:
        raise ValueError("dirty checkout: " + status)

def instrumentation_path(path):
    return path.startswith("tools/engineering/") or path in (
        ".github/workflows/engineering-cache-observe.yml",
        ".github/workflows/engineering-cache-identity.yml",
    )

def collect(root, mode, benchmark_sdk=False, reverse=False):
    started = time.perf_counter()
    if os.name != "nt":
        raise ValueError("Windows observation required")
    native = root / "tools/llama-native"
    sha = run("git", "rev-parse", "HEAD", cwd=root)
    require_clean(root)
    env = os.environ
    if env.get("GGML_CCACHE") != "OFF":
        raise ValueError("GGML_CCACHE must be OFF")
    features = ["vulkan"] if mode == "vulkan" else []
    command = ["cargo", "+1.100.1", "metadata", "--locked", "--offline",
               "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"]
    if features:
        command += ["--features", ",".join(features)]
    phases = {}
    phase = time.perf_counter()
    metadata = json.loads(run(*command, cwd=native))
    phases['metadata'] = time.perf_counter() - phase
    phase = time.perf_counter()
    dependencies = []
    for package in metadata["packages"]:
        if package["source"] is None:
            continue
        dependencies.append((package["id"], tree_hash(Path(package["manifest_path"]).parent)))
    if not dependencies:
        raise ValueError("no resolved external dependencies")
    phases['dependency_hashes'] = time.perf_counter() - phase
    phase = time.perf_counter()
    tracked = run("git", "ls-files", cwd=root).splitlines()
    build_inputs = [(p, file_hash(root / p)) for p in tracked
                    if not instrumentation_path(p) and (p.startswith(("tools/llama-native/", ".github/ci/", ".github/workflows/"))
                    or Path(p).name in ("Cargo.toml", "Cargo.lock", "config", "config.toml", "rust-toolchain.toml"))]
    phases['build_inputs'] = time.perf_counter() - phase
    phase = time.perf_counter()
    cl = Path(run("where.exe", "cl.exe").splitlines()[0])
    sdk = Path(env["WindowsSdkDir"]) / "Include" / env["WindowsSDKVersion"].strip("\\/")
    flags = {k:v for k,v in env.items() if k.upper().startswith(("CARGO_", "CMAKE_", "GGML_", "LLAMA_", "RUST", "VULKAN_")) and not any(s in k.upper() for s in ("TOKEN", "PASSWORD", "SECRET", "CREDENTIAL"))}
    flags.update({k:env.get(k,"") for k in ("CL","_CL_","CFLAGS","CXXFLAGS","LDFLAGS","INCLUDE","LIB","LIBPATH")})
    phase = time.perf_counter()
    sdk_samples = []
    if benchmark_sdk:
        sdk_digest, sdk_samples = sdk_ab(sdk, reverse=reverse)
        print('SDK A/B: ' + json.dumps(sdk_samples), flush=True)
    else:
        sdk_digest = tree_hash(sdk, workers=4)
    phases['sdk_headers'] = time.perf_counter() - phase
    phase = time.perf_counter()
    instrumentation = digest([(p, file_hash(root / p)) for p in tracked if instrumentation_path(p)])
    inputs = {
        "rustc":run("rustc","+1.100.1","-Vv"), "cargo":run("cargo","+1.100.1","-V"),
        "msvc":file_hash(cl), "sdk":sdk_digest,
        "cmake":run("cmake","--version"), "generator":env["CMAKE_GENERATOR"],
        "libclang":file_hash(Path(env["LIBCLANG_PATH"])/"libclang.dll"),
        "image":env["ImageOS"]+"/"+env["ImageVersion"], "target":"x86_64-pc-windows-msvc",
        "flags":digest(flags), "features":json.dumps(features),
        "lock_sha256":file_hash(native/"Cargo.lock"),
        "dependency_sources_sha256":digest(sorted(dependencies)),
        "build_inputs_sha256":digest(build_inputs)}
    phases['remaining_tools'] = time.perf_counter() - phase
    require_clean(root)
    print('Fingerprint phases: ' + json.dumps(phases, sort_keys=True), flush=True)
    elapsed = time.perf_counter() - started
    print(f"Fingerprint collection seconds: {elapsed:.6f}", flush=True)
    return {"identity":identity(mode,sha,inputs),"inputs":inputs,"collection_seconds":elapsed,"phases_seconds":phases,"instrumentation_sha256":instrumentation,"sdk_ab_samples":sdk_samples,
            "run_id":env["GITHUB_RUN_ID"],"run_attempt":env["GITHUB_RUN_ATTEMPT"],
            "runner":env["RUNNER_NAME"],"compatibility_scope":"experimental-v2","status":"OBSERVED_NOT_APPROVED"}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode",choices=("cpu","vulkan"),required=True)
    parser.add_argument("--benchmark-sdk", action="store_true")
    parser.add_argument("--reverse", action="store_true")
    parser.add_argument("--output",type=Path,required=True)
    args=parser.parse_args()
    result=collect(Path(__file__).resolve().parents[2],args.mode, benchmark_sdk=args.benchmark_sdk, reverse=args.reverse)
    args.output.write_text(json.dumps(result,indent=2,sort_keys=True)+"\n",encoding="utf-8")

if __name__=="__main__":
    main()
