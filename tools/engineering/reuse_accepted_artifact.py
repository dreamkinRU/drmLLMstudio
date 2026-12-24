"""Fail-closed reuse of an accepted artifact for packaging-only revisions."""
import subprocess
import sys
import hashlib
import json
from pathlib import Path

BASE = "fb8ff70249f33f999419e1f35c3ed585b8502724"
RUN = "51448450838"
ARTIFACT = "drmLLMstudio-Modular-Preview"
PINNED = {
    ".github/ci/desktop-cache-identity.py": "ab7b386e1ef827c0abc1bc3e3bbc6dcc77721a97",
    ".github/ci/native-cache-identity.py": "3748f459bc2e1d2cf949d1b51e31e524d20bd7fe",
    ".github/workflows/desktop-candidate.yml": "18254f40db6ee00cd73b55a3275804176b22d890"
}
ALLOWED = set(PINNED) | {
           "packages/visual/tests/desktop-browser.py",
           "apps/desktop/scripts/test_portable_update.ps1",
           "tools/engineering/reuse_accepted_artifact.py",
           "tools/engineering/test_reuse_accepted_artifact.py"}

def verify_revision():
    changed = subprocess.check_output(
        ["git", "diff", "--name-only", "-z", BASE, "HEAD"]).decode().split("\0")
    unexpected = set(filter(None, changed)) - ALLOWED
    if unexpected:
        raise SystemExit("Artifact reuse denied: " + repr(sorted(unexpected)))
    for path, expected in PINNED.items():
        actual = subprocess.check_output(["git", "rev-parse", "HEAD:" + path], text=True).strip()
        if actual != expected:
            raise SystemExit("Unreviewed CI contract: " + path)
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
    metadata = json.loads(subprocess.check_output(["gh", "api", "repos/dreamkinRU/drmLLMstudio/actions/artifacts/17710224873"], text=True))
    if (metadata["id"] != 17710224873 or metadata["name"] != ARTIFACT
            or metadata["expired"] or metadata["workflow_run"]["id"] != int(RUN)
            or metadata["workflow_run"]["head_sha"] != BASE
            or metadata["digest"] != "sha256:595ccf5818ac9c7012b6d5ea7eb610f8827d85e7c975841071099fe232aaae89"):
        raise SystemExit("Artifact provenance mismatch")
    subprocess.run(["gh", "run", "download", RUN, "--repo", "dreamkinRU/drmLLMstudio",
                    "--name", ARTIFACT, "--dir", str(root)], check=True)
    verify_files(root)
    print("PASS accepted artifact reuse; no compiler invoked")
