"""Stage a modular Preview from trusted CI artifact directories; never publish Stable."""
import argparse
import hashlib
from pathlib import Path
import shutil

BASE = ("drmLLMstudio.exe", "README.md")
RUNTIME = ("drm-stdio-local-worker.exe", "ggml-base.dll", "ggml-cpu.dll",
           "ggml-vulkan.dll", "ggml.dll", "llama-common.dll", "llama.dll",
           "drm-shaders.pack")
SKIN = ("drmSkinStudio.zip", "drmSkinStudio.zip.sha256")

def stage(desktop, runtime, output, skin=None):
    sources = [(desktop / n, n) for n in BASE] + [(runtime / n, n) for n in RUNTIME]
    for path, name in sources:
        if not path.is_file() or path.is_symlink() or not path.stat().st_size:
            raise ValueError(f"Missing or invalid asset: {name}")
    if sum((runtime / n).stat().st_size for n in RUNTIME) > 49901568:
        raise ValueError("Runtime exceeds legacy size budget")
    skin_sources = []
    if skin is not None:
        skin_sources = [(skin / n, n) for n in SKIN]
        for path, name in skin_sources:
            if not path.is_file() or path.is_symlink() or not path.stat().st_size:
                raise ValueError(f"Missing or invalid asset: {name}")
        digest = hashlib.sha256((skin / SKIN[0]).read_bytes()).hexdigest()
        checksum = (skin / SKIN[1]).read_text(encoding="ascii").split()
        if len(checksum) != 2 or checksum[0].lower() != digest or checksum[1].lstrip("*") != SKIN[0]:
            raise ValueError("Skin Studio checksum mismatch")
    output.mkdir(parents=True, exist_ok=False)
    lines = []
    for path, name in sources:
        target = output / name
        shutil.copyfile(path, target)
        digest = hashlib.sha256(target.read_bytes()).hexdigest()
        if digest != hashlib.sha256(path.read_bytes()).hexdigest():
            raise ValueError(f"Copy verification failed: {name}")
        lines.append(f"{digest}  {name}")
    manifest = "\n".join(lines) + "\n"
    if len(manifest.encode("ascii")) > 1024:
        raise ValueError("Manifest exceeds updater limit")
    (output / "SHA256SUMS.txt").write_bytes(manifest.encode("ascii"))
    for path, name in skin_sources:
        target = output / name
        shutil.copyfile(path, target)
        if hashlib.sha256(target.read_bytes()).digest() != hashlib.sha256(path.read_bytes()).digest():
            raise ValueError(f"Copy verification failed: {name}")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("desktop", "runtime", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--skin", type=Path)
    args = parser.parse_args()
    stage(args.desktop, args.runtime, args.output, args.skin)
