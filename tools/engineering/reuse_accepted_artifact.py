"""Fail-closed reuse of an accepted artifact for packaging-only revisions."""
import subprocess
import sys
import hashlib
from pathlib import Path

BASE = "fb8ff70249f33f999419e1f35c3ed585b8502724"
RUN = "51448450838"
ARTIFACT = "drmLLMstudio-Modular-Preview"
ALLOWED = {".github/workflows/desktop-candidate.yml",
           "tools/engineering/reuse_accepted_artifact.py",
           "tools/engineering/test_reuse_accepted_artifact.py"}

def verify_revision():
    changed = subprocess.check_output(
        ["git", "diff", "--name-only", "-z", BASE, "HEAD"]).decode().split("\0")
    unexpected = set(filter(None, changed)) - ALLOWED
    if unexpected:
        raise SystemExit("Artifact reuse denied: " + repr(sorted(unexpected)))
    if subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=no"]).strip():
        raise SystemExit("Dirty checkout")

def verify_files(root):
    expected = {"drmLLMstudio.exe", "README.md", "drm-stdio-local-worker.exe",
                "ggml-base.dll", "ggml-cpu.dll", "ggml-vulkan.dll", "ggml.dll",
                "llama-common.dll", "llama.dll", "drm-shaders.pack"}
    seen = set()
    for line in (root / "SHA256SUMS.txt").read_text().splitlines():
        digest, name = line.split(maxsplit=1)
        if name not in expected or name in seen:
            raise SystemExit("Invalid inventory")
        path = root / name
        if path.is_symlink() or hashlib.sha256(path.read_bytes()).hexdigest() != digest.lower():
            raise SystemExit("Hash mismatch: " + name)
        seen.add(name)
    if seen != expected or {p.name for p in root.iterdir()} != expected | {"SHA256SUMS.txt"}:
        raise SystemExit("Incomplete or unexpected inventory")

if __name__ == "__main__":
    verify_revision()
    root = Path(sys.argv[1])
    if root.exists():
        raise SystemExit("Output must not exist")
    subprocess.run(["gh", "run", "download", RUN, "--repo", "dreamkinRU/drmLLMstudio",
                    "--name", ARTIFACT, "--dir", str(root)], check=True)
    verify_files(root)
    print("PASS accepted artifact reuse; no compiler invoked")
