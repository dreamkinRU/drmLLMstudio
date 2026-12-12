"""Fail-closed protocol for a quarantined, cross-revision compiled-target experiment.

Never restores compiled files. A separate experiment may measure and transport an
artifact only after this protocol confirms exact provenance and compatibility.
This is not a production cache authorization or a test-result cache.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

HEX40 = re.compile(r"[0-9a-f]{40}\Z")
HEX64 = re.compile(r"[0-9a-f]{64}\Z")
REQUIRED = {"schema", "mode", "source_sha", "compatibility_sha256",
            "cache_authorized"}

def require_observation(value, *, mode=None):
    if not isinstance(value, dict) or set(value) != REQUIRED:
        raise ValueError("invalid observation fields")
    if value["schema"] != 1 or value["mode"] not in ("cpu", "vulkan"):
        raise ValueError("unsupported schema or mode")
    if mode is not None and value["mode"] != mode:
        raise ValueError("backend mismatch")
    if not isinstance(value["source_sha"], str) or not HEX40.fullmatch(value["source_sha"]):
        raise ValueError("invalid source SHA")
    if not isinstance(value["compatibility_sha256"], str) or not HEX64.fullmatch(value["compatibility_sha256"]):
        raise ValueError("invalid compatibility SHA256")
    if value["cache_authorized"] is not False:
        raise ValueError("production cache authorization must be false")
    return value

def plan(previous, candidate):
    old = require_observation(previous)
    new = require_observation(candidate, mode=old["mode"])
    if old["source_sha"] == new["source_sha"]:
        raise ValueError("requires independent source revisions")
    if old["compatibility_sha256"] != new["compatibility_sha256"]:
        return {"schema": 1, "status": "NOT_COMPARABLE", "reason": "incompatible compilation inputs",
                "cache_authorized": False, "artifact_restore_allowed": False}
    return {"schema": 1, "status": "COMPATIBLE_INPUTS_ONLY",
            "source_sha_previous": old["source_sha"],
            "source_sha_candidate": new["source_sha"],
            "compatibility_sha256": old["compatibility_sha256"],
            "cache_authorized": False, "artifact_restore_allowed": False,
            "tests_must_run": True}

def sha256_file(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()

def validate_artifact(manifest, artifact_path, *, expected_source_sha, expected_mode):
    if not isinstance(manifest, dict) or set(manifest) != {
        "schema", "source_sha", "mode", "artifact_sha256", "target_relative_path",
        "trusted_build", "tests_passed"}:
        raise ValueError("invalid manifest")
    if manifest["schema"] != 1 or manifest["mode"] != expected_mode:
        raise ValueError("backend mismatch")
    if manifest["source_sha"] != expected_source_sha or not HEX40.fullmatch(expected_source_sha):
        raise ValueError("source mismatch")
    if manifest["trusted_build"] is not False or manifest["tests_passed"] is not False:
        raise ValueError("manifest must not assert trust or test results")
    if manifest["target_relative_path"] != "quarantine/native-target.zip":
        raise ValueError("invalid target path")
    digest = manifest["artifact_sha256"]
    if not isinstance(digest, str) or not HEX64.fullmatch(digest):
        raise ValueError("invalid digest")
    if sha256_file(artifact_path) != digest:
        raise ValueError("artifact SHA256 mismatch")
    return {"integrity_checked": True, "execution_authorized": False,
            "restore_authorized": False, "tests_must_run": True}

def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args(argv)
    try:
        result = plan(json.loads(args.previous.read_text(encoding="utf-8")),
                      json.loads(args.candidate.read_text(encoding="utf-8")))
    except (OSError, ValueError, TypeError) as error:
        print("BLOCKED: " + str(error), file=sys.stderr)
        return 1
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, sort_keys=True))
    return 0 if result["status"] == "COMPATIBLE_INPUTS_ONLY" else 2

if __name__ == "__main__":
    sys.exit(main())
