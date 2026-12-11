"""Trusted-host staging verification; never accepts digests from the worker."""
import hashlib
import hmac
from pathlib import Path


def verify_component(path: Path, expected: str) -> None:
    if len(expected) != 64 or any(c not in "0123456789abcdef" for c in expected):
        raise ValueError("invalid trusted SHA-256")
    if not path.is_file() or path.is_symlink():
        raise ValueError("invalid component")
    with path.open("rb") as stream:
        actual = hashlib.file_digest(stream, "sha256").hexdigest()
    if not hmac.compare_digest(actual, expected):
        raise ValueError("component digest mismatch")


def verify_stage(root: Path, worker_sha256: str, model_sha256: str) -> None:
    """Caller must exclusively own staging and supply authenticated digests."""
    verify_component(root / "ro" / "drm-llama-worker.exe", worker_sha256)
    verify_component(root / "ro" / "model.gguf", model_sha256)
