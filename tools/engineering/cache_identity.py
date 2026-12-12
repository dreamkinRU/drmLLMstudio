"""Experimental identity only; never authorizes restoring or executing a cache."""
import hashlib
import json
import re

REQUIRED = frozenset(("rustc", "cargo", "msvc", "sdk", "cmake", "generator",
                      "libclang", "image", "target", "flags", "features",
                      "lock_sha256", "dependency_sources_sha256", "build_inputs_sha256"))
HEX = re.compile(r"[0-9a-f]{64}")

def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":"),
                                     ensure_ascii=True).encode("ascii")).hexdigest()

def identity(mode, source_sha, inputs):
    if mode not in ("cpu", "vulkan"):
        raise ValueError("invalid mode")
    if not re.fullmatch(r"[0-9a-f]{40}", source_sha):
        raise ValueError("invalid source SHA")
    if set(inputs) != REQUIRED or any(not isinstance(v, str) or not v.strip()
                                     for v in inputs.values()):
        raise ValueError("incomplete or unknown compatibility inputs")
    for key in ("lock_sha256", "dependency_sources_sha256", "build_inputs_sha256"):
        if not HEX.fullmatch(inputs[key]):
            raise ValueError("invalid input digest: " + key)
    return {"schema": 1, "mode": mode, "source_sha": source_sha,
            "compatibility_sha256": digest({"schema": 1, "mode": mode, "inputs": inputs}),
            "cache_authorized": False}

def acceptance(build, run_id, job_id, evidence_sha256):
    if any(type(v) is not int or v <= 0 for v in (run_id, job_id)):
        raise ValueError("invalid run/job identity")
    if not HEX.fullmatch(evidence_sha256):
        raise ValueError("invalid evidence digest")
    return {"build": build, "run_id": run_id, "job_id": job_id,
            "evidence_sha256": evidence_sha256, "verified": False}
