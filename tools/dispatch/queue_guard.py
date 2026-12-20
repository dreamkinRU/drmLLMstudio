"""B074/D1-34: pure guard for exactly one queue-state delta under CAS.

Reuses the independently approved D1-02 validator (dispatch_events.check):
OPEN→CLAIMED and CLAIMED→REVIEW/BLOCKED are the only allowed worker events.
Stale-owner changes, worker DONE, repeated events and any second slot change
are rejected. The CAS expected_sha of the `before` snapshot and force=false
remain mandatory; this validator never replaces the atomic push.
Standard library only; no I/O, no mutation of inputs.
"""
import hashlib
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "engineering"))
from dispatch_events import check

_SHA = re.compile(r"[a-f0-9]{40}")


def blob_sha(state: dict) -> str:
    """Git blob SHA-1 of the canonical state serialization."""
    raw = json.dumps(state, ensure_ascii=False, indent=2).encode("utf-8") + b"\n"
    return hashlib.sha1(b"blob %d\0" % len(raw) + raw).hexdigest()


def guard(expected_sha: str, before: dict, after: dict, force: bool = False) -> str:
    """Return the sole changed slot ID, or raise ValueError.

    force must stay False; expected_sha must equal the blob SHA-1 of the
    canonical `before` snapshot (CAS); the delta itself is validated by the
    approved D1-02 check.
    """
    if force:
        raise ValueError("force is forbidden")
    if not isinstance(expected_sha, str) or not _SHA.fullmatch(expected_sha):
        raise ValueError("expected_sha must be a full SHA-1")
    if blob_sha(before) != expected_sha:
        raise ValueError("expected_sha does not match the before snapshot")
    return check(before, after)
