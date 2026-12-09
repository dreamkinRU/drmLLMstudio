"""Download one small published, pinned reference file; verify before any model parsing.

Run only in disposable engineering CI. No model is included in release artifacts.
"""
import hashlib
import os
from pathlib import Path
import shutil
import sys
import urllib.request

URL = "https://huggingface.co/ggml-org/tiny-llamas/resolve/def3e2dd70df35ecbf6403ea347de4c5977220c1/stories260K.gguf"
SIZE = 1185376
SHA = "047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b"

if os.environ.get("GITHUB_ACTIONS") != "true":
    raise RuntimeError("reference staging is CI-only")
repo = Path(__file__).resolve().parents[2]
stage = Path(os.environ["RUNNER_TEMP"]) / ("drm-reference-" + os.environ["GITHUB_RUN_ID"] + "-" + os.environ["GITHUB_RUN_ATTEMPT"])
stage.mkdir(exist_ok=False)
with urllib.request.urlopen(URL, timeout=30) as response:
    data = response.read(SIZE + 1)
if len(data) != SIZE or hashlib.sha256(data).hexdigest() != SHA:
    raise RuntimeError("reference integrity mismatch")
(stage / "reference.gguf").write_bytes(data)
for name, source in (
    ("drm-llama-reference.exe", repo / "tools/llama-native/target/release/drm-llama-reference.exe"),
    ("drm-sandbox-fixture.exe", repo / "tools/sandbox-compat/target/release/drm-sandbox-fixture.exe"),
):
    if not source.is_file() or source.stat().st_size > 128 * 1024 * 1024:
        raise RuntimeError("missing or oversized same-job executable")
    shutil.copyfile(source, stage / name)
    sha = hashlib.sha256(source.read_bytes()).hexdigest()
    if hashlib.sha256((stage / name).read_bytes()).hexdigest() != sha:
        raise RuntimeError("same-job executable copy mismatch")
    print(f"{name} sha256={sha}")
print(f"reference.gguf bytes={SIZE} sha256={SHA}")
with open(os.environ["GITHUB_ENV"], "a", encoding="utf-8") as env:
    env.write(f"DRM_REFERENCE_STAGE={stage}\n")
