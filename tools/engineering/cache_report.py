#!/usr/bin/env python3
"""Report GitHub Actions cache hygiene and optionally prune old non-primary entries."""
from __future__ import annotations

import argparse
from datetime import datetime, timedelta, timezone
import json
from pathlib import Path
import re
import subprocess
import sys
from typing import Any, Callable

REPOSITORY = re.compile(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+\Z")
TRAILING_HASH = re.compile(r"-[0-9a-f]{64}\Z")


class CacheReportError(RuntimeError):
    pass


def _time(value: object, field: str) -> datetime:
    if not isinstance(value, str) or not value:
        raise CacheReportError(f"Invalid cache {field}")
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as error:
        raise CacheReportError(f"Invalid cache {field}: {value}") from error
    if parsed.tzinfo is None:
        raise CacheReportError(f"Cache {field} must include a timezone")
    return parsed.astimezone(timezone.utc)


def _iso(value: datetime) -> str:
    return value.astimezone(timezone.utc).isoformat().replace("+00:00", "Z")


def restore_group(key: str, prefixes: list[str]) -> str:
    matches = [prefix for prefix in prefixes if prefix and key.startswith(prefix)]
    if matches:
        return max(matches, key=len)
    return TRAILING_HASH.sub("-", key)


def fetch_caches(
    repository: str,
    runner: Callable[..., subprocess.CompletedProcess] | None = None,
) -> list[dict[str, Any]]:
    runner = runner or subprocess.run
    if not REPOSITORY.fullmatch(repository):
        raise CacheReportError("Repository must use owner/name form")
    caches: list[dict[str, Any]] = []
    for page in range(1, 101):
        result = runner(
            ["gh", "api", f"repos/{repository}/actions/caches?per_page=100&page={page}"],
            check=False,
            capture_output=True,
            text=True,
            timeout=60,
        )
        if result.returncode != 0:
            raise CacheReportError(result.stderr.strip() or f"gh api failed on page {page}")
        try:
            payload = json.loads(result.stdout)
        except json.JSONDecodeError as error:
            raise CacheReportError(f"Invalid gh api JSON on page {page}: {error}") from error
        items = payload.get("actions_caches")
        total = payload.get("total_count")
        if not isinstance(items, list) or not isinstance(total, int) or total < 0:
            raise CacheReportError("Unexpected Actions caches response")
        caches.extend(items)
        if len(caches) >= total:
            break
        if not items:
            raise CacheReportError("Actions cache pagination ended before total_count")
    else:
        raise CacheReportError("Actions cache pagination exceeds 100 pages")
    return caches


def build_report(
    repository: str,
    caches: list[dict[str, Any]],
    now: datetime,
    primary_keys: set[str] | None = None,
    primary_ref: str = "refs/heads/main",
    restore_prefixes: list[str] | None = None,
    max_age_days: int = 14,
) -> dict[str, Any]:
    primary_keys = primary_keys or set()
    restore_prefixes = restore_prefixes or []
    cutoff = now - timedelta(days=max_age_days)
    normalized: list[dict[str, Any]] = []
    ids: set[int] = set()
    for item in caches:
        if not isinstance(item, dict):
            raise CacheReportError("Cache entry must be an object")
        cache_id = item.get("id")
        key = item.get("key")
        size = item.get("size_in_bytes")
        ref = item.get("ref")
        if not isinstance(cache_id, int) or isinstance(cache_id, bool) or cache_id <= 0:
            raise CacheReportError("Invalid cache ID")
        if cache_id in ids:
            raise CacheReportError(f"Duplicate cache ID {cache_id}")
        ids.add(cache_id)
        if not isinstance(key, str) or not key or not isinstance(ref, str) or not ref:
            raise CacheReportError(f"Invalid cache identity for ID {cache_id}")
        if not isinstance(size, int) or isinstance(size, bool) or size < 0:
            raise CacheReportError(f"Invalid cache size for ID {cache_id}")
        accessed_value = item.get("last_accessed_at") or item.get("created_at")
        accessed = _time(accessed_value, "last_accessed_at/created_at")
        created = _time(item.get("created_at"), "created_at")
        primary = key in primary_keys or ref == primary_ref
        old = accessed < cutoff
        normalized.append(
            {
                "id": cache_id,
                "key": key,
                "version": str(item.get("version") or ""),
                "ref": ref,
                "sizeBytes": size,
                "sizeMiB": round(size / (1024 * 1024), 2),
                "createdAt": _iso(created),
                "lastAccessedAt": _iso(accessed),
                "ageDays": round(max(0.0, (now - accessed).total_seconds() / 86400), 2),
                "restoreGroup": restore_group(key, restore_prefixes),
                "primary": primary,
                "pruneCandidate": old and not primary,
            }
        )
    normalized.sort(key=lambda item: (item["restoreGroup"], item["key"], item["id"]))
    grouped: dict[str, list[dict[str, Any]]] = {}
    for item in normalized:
        grouped.setdefault(item["restoreGroup"], []).append(item)
    groups = [
        {
            "restoreGroup": group,
            "count": len(items),
            "totalBytes": sum(item["sizeBytes"] for item in items),
            "duplicate": len(items) > 1,
            "cacheIds": [item["id"] for item in items],
        }
        for group, items in sorted(grouped.items())
    ]
    candidates = [item["id"] for item in normalized if item["pruneCandidate"]]
    return {
        "schema": "drm.cache-hygiene.v1",
        "status": "OK",
        "repository": repository,
        "generatedAt": _iso(now),
        "maxAgeDays": max_age_days,
        "primaryRef": primary_ref,
        "primaryKeys": sorted(primary_keys),
        "totalCount": len(normalized),
        "totalBytes": sum(item["sizeBytes"] for item in normalized),
        "totalMiB": round(sum(item["sizeBytes"] for item in normalized) / (1024 * 1024), 2),
        "duplicateGroupCount": sum(group["duplicate"] for group in groups),
        "pruneCandidateCount": len(candidates),
        "pruneCandidateBytes": sum(item["sizeBytes"] for item in normalized if item["pruneCandidate"]),
        "groups": groups,
        "caches": normalized,
        "prune": {"requested": False, "dryRun": True, "candidateIds": candidates, "deletedIds": [], "errors": []},
    }


def _cell(value: object) -> str:
    return str(value).replace("|", "\\|").replace("\n", " ")


def render_summary(report: dict[str, Any]) -> str:
    lines = [
        "## Actions cache hygiene",
        "",
        f"Caches: **{report['totalCount']}**; total: **{report['totalMiB']} MiB**; duplicate restore groups: **{report['duplicateGroupCount']}**; old non-primary candidates: **{report['pruneCandidateCount']}** ({report['pruneCandidateBytes']} bytes).",
        "",
        "Report mode is dry-run unless `--prune` was explicitly supplied. Exact primary keys and the primary ref are protected.",
        "",
        "| ID | MiB | Age days | Primary | Prune candidate | Ref | Restore group | Key |",
        "| ---: | ---: | ---: | --- | --- | --- | --- | --- |",
    ]
    for item in report["caches"]:
        lines.append(
            f"| {item['id']} | {item['sizeMiB']} | {item['ageDays']} | {item['primary']} | {item['pruneCandidate']} | {_cell(item['ref'])} | {_cell(item['restoreGroup'])} | `{_cell(item['key'])}` |"
        )
    duplicates = [group for group in report["groups"] if group["duplicate"]]
    if duplicates:
        lines.extend(["", "### Duplicate restore groups", "", "| Restore group | Count | Total bytes | Cache IDs |", "| --- | ---: | ---: | --- |"])
        for group in duplicates:
            lines.append(f"| `{_cell(group['restoreGroup'])}` | {group['count']} | {group['totalBytes']} | {_cell(', '.join(map(str, group['cacheIds'])))} |")
    lines.append("")
    return "\n".join(lines)


def prune(
    report: dict[str, Any],
    runner: Callable[..., subprocess.CompletedProcess] | None = None,
) -> None:
    runner = runner or subprocess.run
    report["prune"]["requested"] = True
    report["prune"]["dryRun"] = False
    repository = report["repository"]
    for cache_id in report["prune"]["candidateIds"]:
        result = runner(
            ["gh", "api", "-X", "DELETE", f"repos/{repository}/actions/caches/{cache_id}"],
            check=False,
            capture_output=True,
            text=True,
            timeout=60,
        )
        if result.returncode == 0:
            report["prune"]["deletedIds"].append(cache_id)
        else:
            report["prune"]["errors"].append(f"Cache {cache_id}: {result.stderr.strip() or result.returncode}")
    if report["prune"]["errors"]:
        report["status"] = "ERROR"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repository", required=True)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--summary", type=Path)
    parser.add_argument("--primary-key", action="append", default=[])
    parser.add_argument("--primary-ref", default="refs/heads/main")
    parser.add_argument("--restore-prefix", action="append", default=[])
    parser.add_argument("--max-age-days", type=int, default=14)
    parser.add_argument("--now")
    parser.add_argument("--prune", action="store_true")
    args = parser.parse_args(argv)
    try:
        if args.max_age_days < 1:
            raise CacheReportError("max-age-days must be positive")
        now = _time(args.now, "now") if args.now else datetime.now(timezone.utc)
        caches = fetch_caches(args.repository)
        report = build_report(
            args.repository,
            caches,
            now,
            set(args.primary_key),
            args.primary_ref,
            args.restore_prefix,
            args.max_age_days,
        )
        if args.prune:
            prune(report)
        encoded = json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n"
        if args.output:
            args.output.write_text(encoded, encoding="utf-8")
        summary = render_summary(report)
        if args.summary:
            with args.summary.open("a", encoding="utf-8") as stream:
                stream.write(summary)
        print(summary, end="")
        return 2 if report["status"] == "ERROR" else 0
    except (CacheReportError, OSError, subprocess.TimeoutExpired) as error:
        print(f"Cache report failed: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
