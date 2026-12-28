#!/usr/bin/env python3
"""Add evidence links and comparable previous-run trends to skin latency reports."""
from __future__ import annotations

import argparse
from datetime import datetime
import io
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
from typing import Any, Callable
from urllib.parse import quote, urlparse
from zipfile import BadZipFile, ZipFile

REPOSITORY = re.compile(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+\Z")
SHA40 = re.compile(r"[0-9a-f]{40}\Z")
WORKFLOW_FILE = re.compile(r"[A-Za-z0-9_.-]+\.yml\Z")
MAX_ARTIFACT_BYTES = 20 * 1024 * 1024
MAX_JSON_BYTES = 1024 * 1024


class TrendError(RuntimeError):
    pass


def build_evidence_url(environ: dict[str, str]) -> str | None:
    server = environ.get("GITHUB_SERVER_URL", "https://github.com").rstrip("/")
    repository = environ.get("GITHUB_REPOSITORY", "")
    run_id = environ.get("GITHUB_RUN_ID", "")
    if not REPOSITORY.fullmatch(repository) or not run_id.isdigit():
        return None
    parsed = urlparse(server)
    if parsed.scheme != "https" or not parsed.hostname or parsed.username or parsed.password:
        return None
    return f"{server}/{repository}/actions/runs/{run_id}#artifacts"


def unavailable(reason: str, metadata: dict[str, Any] | None = None) -> dict[str, Any]:
    return {
        "status": "UNAVAILABLE",
        "reason": reason,
        "previous": metadata,
        "deltas": None,
    }


def compare(current: dict[str, Any], previous: dict[str, Any], metadata: dict[str, Any]) -> dict[str, Any]:
    reasons: list[str] = []
    for field in ("target_ms", "environment", "browser"):
        if current.get(field) != previous.get(field):
            reasons.append(f"{field} differs")
    for field in ("warmups", "measurements"):
        current_items = current.get(field)
        previous_items = previous.get(field)
        if not isinstance(current_items, list) or not isinstance(previous_items, list) or len(current_items) != len(previous_items):
            reasons.append(f"{field} count differs")
    current_measurements = current.get("measurements")
    previous_measurements = previous.get("measurements")
    current_measurements = current_measurements if isinstance(current_measurements, list) else []
    previous_measurements = previous_measurements if isinstance(previous_measurements, list) else []
    current_profiles = [item.get("profile") if isinstance(item, dict) else None for item in current_measurements]
    previous_profiles = [item.get("profile") if isinstance(item, dict) else None for item in previous_measurements]
    if current_profiles != previous_profiles or any(profile is None for profile in current_profiles + previous_profiles):
        reasons.append("measurement profiles differ")
    if current.get("errors") or previous.get("errors"):
        reasons.append("browser errors present")
    for field in ("median_ms", "p95_ms", "max_ms"):
        for label, result in (("current", current), ("previous", previous)):
            value = result.get(field)
            if not isinstance(value, (int, float)) or isinstance(value, bool) or not math.isfinite(value):
                reasons.append(f"{label} {field} unavailable")
    for label, result in (("current", current), ("previous", previous)):
        value = result.get("over_100_ms")
        if not isinstance(value, int) or isinstance(value, bool) or value < 0:
            reasons.append(f"{label} over_100_ms unavailable")
    if reasons:
        return unavailable("; ".join(sorted(set(reasons))), metadata)
    deltas = {
        "medianMs": current["median_ms"] - previous["median_ms"],
        "p95Ms": current["p95_ms"] - previous["p95_ms"],
        "maxMs": current["max_ms"] - previous["max_ms"],
        "over100Ms": current["over_100_ms"] - previous["over_100_ms"],
    }
    return {"status": "COMPARABLE", "reason": None, "previous": metadata, "deltas": deltas}


def attach_context(result: dict[str, Any], environ: dict[str, str]) -> dict[str, Any]:
    result["evidence_url"] = build_evidence_url(environ)
    result["evidence_artifact"] = environ.get("DRM_LATENCY_ARTIFACT_NAME")
    previous_path = environ.get("DRM_PREVIOUS_LATENCY_JSON")
    metadata_path = environ.get("DRM_PREVIOUS_METADATA_JSON")
    if not previous_path or not metadata_path:
        result["trend"] = unavailable("previous artifact not supplied")
        return result
    try:
        previous_file = Path(previous_path)
        metadata_file = Path(metadata_path)
        if not previous_file.is_file() or not metadata_file.is_file():
            result["trend"] = unavailable("previous artifact not available")
            return result
        previous = json.loads(previous_file.read_text(encoding="utf-8"))
        metadata = json.loads(metadata_file.read_text(encoding="utf-8"))
        if not isinstance(previous, dict) or not isinstance(metadata, dict):
            raise TrendError("previous artifact must contain JSON objects")
        if metadata.get("schema") != "drm.skin-latency-previous.v1":
            raise TrendError("previous metadata schema is unsupported")
        if metadata.get("status") != "AVAILABLE":
            result["trend"] = unavailable(str(metadata.get("reason") or "previous artifact unavailable"), metadata)
            return result
        result["trend"] = compare(result, previous, metadata)
    except (OSError, ValueError, TrendError) as error:
        result["trend"] = unavailable(f"previous artifact invalid: {error}")
    return result


def _json_api(endpoint: str, runner: Callable[..., subprocess.CompletedProcess] | None) -> dict[str, Any]:
    result = (runner or subprocess.run)(
        ["gh", "api", endpoint], check=False, capture_output=True, text=True, timeout=60
    )
    if result.returncode != 0:
        raise TrendError(result.stderr.strip() or f"gh api failed: {endpoint}")
    try:
        payload = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise TrendError(f"Invalid GitHub JSON for {endpoint}: {error}") from error
    if not isinstance(payload, dict):
        raise TrendError(f"GitHub response for {endpoint} is not an object")
    return payload


def _bytes_api(endpoint: str, runner: Callable[..., subprocess.CompletedProcess] | None) -> bytes:
    result = (runner or subprocess.run)(
        ["gh", "api", endpoint], check=False, capture_output=True, timeout=120
    )
    if result.returncode != 0:
        stderr = result.stderr.decode("utf-8", errors="replace") if isinstance(result.stderr, bytes) else str(result.stderr)
        raise TrendError(stderr.strip() or f"gh api failed: {endpoint}")
    return result.stdout


def extract_latency_json(archive: bytes) -> dict[str, Any]:
    if len(archive) > MAX_ARTIFACT_BYTES:
        raise TrendError("Previous artifact exceeds 20 MiB")
    try:
        with ZipFile(io.BytesIO(archive)) as bundle:
            members = [item for item in bundle.infolist() if item.filename == "skin-latency.json" or item.filename.endswith("/skin-latency.json")]
            if len(members) != 1:
                raise TrendError("Previous artifact must contain exactly one skin-latency.json")
            member = members[0]
            if member.file_size > MAX_JSON_BYTES:
                raise TrendError("Previous skin-latency.json exceeds 1 MiB")
            data = bundle.read(member)
    except BadZipFile as error:
        raise TrendError(f"Previous artifact is not a valid ZIP: {error}") from error
    try:
        value = json.loads(data.decode("utf-8"))
    except (UnicodeError, json.JSONDecodeError) as error:
        raise TrendError(f"Previous skin-latency.json is invalid: {error}") from error
    if not isinstance(value, dict):
        raise TrendError("Previous skin-latency.json must contain an object")
    return value


def _time(value: object) -> datetime:
    if not isinstance(value, str):
        raise TrendError("Invalid run timestamp")
    parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if parsed.tzinfo is None:
        raise TrendError("Run timestamp must include a timezone")
    return parsed


def previous_artifact(args: argparse.Namespace, runner: Callable[..., subprocess.CompletedProcess] | None = None) -> dict[str, Any]:
    if not REPOSITORY.fullmatch(args.repository) or not WORKFLOW_FILE.fullmatch(args.workflow_file):
        raise TrendError("Invalid repository or workflow file")
    if not args.current_run_id.isdigit() or not args.branch or any(ord(char) < 32 for char in args.branch):
        raise TrendError("Invalid current run ID or branch")
    current = _json_api(f"repos/{args.repository}/actions/runs/{args.current_run_id}", runner)
    current_created = _time(current.get("created_at"))
    endpoint = (
        f"repos/{args.repository}/actions/workflows/{args.workflow_file}/runs"
        f"?status=completed&branch={quote(args.branch, safe='')}&per_page=30"
    )
    listing = _json_api(endpoint, runner)
    runs = listing.get("workflow_runs")
    if not isinstance(runs, list):
        raise TrendError("Invalid workflow runs response")
    searched: list[int] = []
    for run in runs:
        if not isinstance(run, dict) or not isinstance(run.get("id"), int):
            continue
        run_id = run["id"]
        if run_id == int(args.current_run_id) or _time(run.get("created_at")) >= current_created:
            continue
        if run.get("conclusion") not in {"success", "failure", "timed_out", "startup_failure"}:
            continue
        if len(searched) >= 10:
            break
        searched.append(run_id)
        sha = run.get("head_sha")
        if not isinstance(sha, str) or not SHA40.fullmatch(sha):
            continue
        artifact_name = f"{args.artifact_prefix}{sha}"
        artifacts = _json_api(f"repos/{args.repository}/actions/runs/{run_id}/artifacts?per_page=100", runner)
        items = artifacts.get("artifacts")
        total = artifacts.get("total_count")
        if not isinstance(items, list) or not isinstance(total, int) or len(items) != total:
            raise TrendError("Artifact listing is incomplete")
        matches = [item for item in items if item.get("name") == artifact_name and item.get("expired") is False]
        if not matches:
            continue
        if len(matches) != 1:
            raise TrendError(f"Ambiguous artifact {artifact_name} in run {run_id}")
        artifact = matches[0]
        if not isinstance(artifact.get("id"), int) or not isinstance(artifact.get("size_in_bytes"), int):
            raise TrendError("Invalid previous artifact identity")
        if artifact["size_in_bytes"] > MAX_ARTIFACT_BYTES:
            raise TrendError(f"Previous artifact {artifact_name} exceeds 20 MiB")
        archive = _bytes_api(f"repos/{args.repository}/actions/artifacts/{artifact['id']}/zip", runner)
        previous = extract_latency_json(archive)
        metadata = {
            "schema": "drm.skin-latency-previous.v1",
            "status": "AVAILABLE",
            "runId": run_id,
            "runUrl": str(run.get("html_url") or f"https://github.com/{args.repository}/actions/runs/{run_id}"),
            "headSha": sha,
            "artifactId": artifact["id"],
            "artifactName": artifact_name,
            "createdAt": run.get("created_at"),
            "searchedRunIds": searched,
        }
        _write_json(args.output, previous)
        _write_json(args.metadata, metadata)
        return metadata
    metadata = {
        "schema": "drm.skin-latency-previous.v1",
        "status": "UNAVAILABLE",
        "reason": "No earlier completed run with a usable skin-latency artifact",
        "searchedRunIds": searched,
    }
    _write_json(args.metadata, metadata)
    return metadata


def _write_json(path: Path, value: dict[str, Any]) -> None:
    if path.is_symlink() or path.parent.is_symlink() or not path.parent.is_dir():
        raise TrendError(f"Unsafe output path: {path}")
    path.write_text(json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + "\n", encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    previous = subparsers.add_parser("previous")
    previous.add_argument("--repository", required=True)
    previous.add_argument("--workflow-file", required=True)
    previous.add_argument("--branch", required=True)
    previous.add_argument("--current-run-id", required=True)
    previous.add_argument("--artifact-prefix", default="desktop-browser-")
    previous.add_argument("--output", type=Path, required=True)
    previous.add_argument("--metadata", type=Path, required=True)
    args = parser.parse_args(argv)
    try:
        metadata = previous_artifact(args)
        print(f"Previous skin latency: {metadata['status']}")
        return 0
    except (TrendError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        print(f"Previous skin latency unavailable: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
