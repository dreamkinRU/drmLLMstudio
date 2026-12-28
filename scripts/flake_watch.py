#!/usr/bin/env python3
"""Inspect seven days of GitHub Actions attempts and report job-level flake signals."""
from __future__ import annotations

import argparse
from datetime import datetime, timedelta, timezone
import json
from pathlib import Path
import re
import subprocess
import sys
from typing import Any, Callable
from urllib.parse import quote

REPOSITORY = re.compile(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+\Z")
FAILURE_CONCLUSIONS = {"failure", "timed_out", "startup_failure"}
EXECUTION_CONCLUSIONS = FAILURE_CONCLUSIONS | {"success", "cancelled"}


class FlakeWatchError(RuntimeError):
    pass


def _time(value: object, label: str) -> datetime:
    if not isinstance(value, str) or not value:
        raise FlakeWatchError(f"Invalid {label}")
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as error:
        raise FlakeWatchError(f"Invalid {label}: {value}") from error
    if parsed.tzinfo is None:
        raise FlakeWatchError(f"{label} must include a timezone")
    return parsed.astimezone(timezone.utc)


def _iso(value: datetime) -> str:
    return value.astimezone(timezone.utc).isoformat().replace("+00:00", "Z")


def _api(
    endpoint: str,
    runner: Callable[..., subprocess.CompletedProcess] | None,
) -> dict[str, Any]:
    result = (runner or subprocess.run)(
        ["gh", "api", endpoint],
        check=False,
        capture_output=True,
        text=True,
        timeout=60,
    )
    if result.returncode != 0:
        raise FlakeWatchError(result.stderr.strip() or f"gh api failed: {endpoint}")
    try:
        payload = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise FlakeWatchError(f"Invalid GitHub JSON for {endpoint}: {error}") from error
    if not isinstance(payload, dict):
        raise FlakeWatchError(f"GitHub response for {endpoint} is not an object")
    return payload


def fetch_runs(
    repository: str,
    since: datetime,
    max_runs: int,
    runner: Callable[..., subprocess.CompletedProcess] | None = None,
    until: datetime | None = None,
) -> tuple[list[dict[str, Any]], int]:
    created_value = f"{_iso(since)}..{_iso(until)}" if until is not None else ">=" + _iso(since)
    created = quote(created_value, safe="")
    runs: list[dict[str, Any]] = []
    reported_total: int | None = None
    for page in range(1, 101):
        endpoint = f"repos/{repository}/actions/runs?per_page=100&page={page}&created={created}"
        payload = _api(endpoint, runner)
        items = payload.get("workflow_runs")
        total = payload.get("total_count")
        if not isinstance(items, list) or not isinstance(total, int) or total < 0:
            raise FlakeWatchError("Unexpected workflow runs response")
        if reported_total is None:
            reported_total = total
            cap = min(max_runs, 1000)
            if total > cap:
                raise FlakeWatchError(f"Run slice contains {total} runs, above safety cap {cap}; use a narrower time slice")
        elif total != reported_total:
            raise FlakeWatchError("Workflow run total_count changed during pagination")
        if not items:
            if len(runs) == reported_total:
                break
            raise FlakeWatchError("Workflow run pagination ended before total_count")
        runs.extend(items)
        if len(runs) > reported_total:
            raise FlakeWatchError("Workflow run pagination exceeded total_count")
        if len(runs) == reported_total:
            break
    else:
        raise FlakeWatchError("Workflow run pagination exceeds 100 pages")
    if reported_total is None or len(runs) != reported_total:
        raise FlakeWatchError("Workflow run listing is incomplete")
    selected: list[dict[str, Any]] = []
    ids: set[int] = set()
    for item in runs:
        if not isinstance(item, dict) or not isinstance(item.get("id"), int):
            raise FlakeWatchError("Invalid workflow run entry")
        run_id = item["id"]
        if run_id in ids:
            raise FlakeWatchError(f"Duplicate workflow run ID {run_id}")
        ids.add(run_id)
        created_at = _time(item.get("created_at"), "run created_at")
        if created_at < since or until is not None and created_at >= until:
            raise FlakeWatchError(f"Workflow run {run_id} is outside the requested time slice")
        attempt = item.get("run_attempt")
        if not isinstance(attempt, int) or isinstance(attempt, bool) or attempt < 1:
            raise FlakeWatchError(f"Invalid run_attempt for run {run_id}")
        selected.append(item)
    return selected, reported_total


def fetch_attempt(
    repository: str,
    run_id: int,
    attempt: int,
    runner: Callable[..., subprocess.CompletedProcess] | None = None,
) -> dict[str, Any]:
    payload = _api(f"repos/{repository}/actions/runs/{run_id}/attempts/{attempt}", runner)
    if payload.get("id") != run_id or payload.get("run_attempt") != attempt:
        raise FlakeWatchError(f"Attempt identity mismatch for run {run_id} attempt {attempt}")
    return payload


def fetch_jobs(
    repository: str,
    run_id: int,
    attempt: int,
    runner: Callable[..., subprocess.CompletedProcess] | None = None,
) -> list[dict[str, Any]]:
    jobs: list[dict[str, Any]] = []
    reported_total: int | None = None
    for page in range(1, 11):
        endpoint = f"repos/{repository}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100&page={page}"
        payload = _api(endpoint, runner)
        items = payload.get("jobs")
        total = payload.get("total_count")
        if not isinstance(items, list) or not isinstance(total, int) or total < 0:
            raise FlakeWatchError(f"Unexpected jobs response for run {run_id} attempt {attempt}")
        if reported_total is None:
            reported_total = total
            if total > 1000:
                raise FlakeWatchError(f"Job count {total} exceeds the 1000-listing boundary")
        elif total != reported_total:
            raise FlakeWatchError("Job total_count changed during pagination")
        if not items:
            if len(jobs) == reported_total:
                break
            raise FlakeWatchError("Job pagination ended before total_count")
        jobs.extend(items)
        if len(jobs) > reported_total:
            raise FlakeWatchError("Job pagination exceeded total_count")
        if len(jobs) == reported_total:
            break
    else:
        raise FlakeWatchError("Job pagination exceeds 10 pages")
    if reported_total is None or len(jobs) != reported_total:
        raise FlakeWatchError(f"Job count mismatch for run {run_id} attempt {attempt}")
    return jobs


def _run_identity(run: dict[str, Any], repository: str) -> dict[str, Any]:
    run_id = run.get("id")
    attempt = run.get("run_attempt")
    if not isinstance(run_id, int) or not isinstance(attempt, int):
        raise FlakeWatchError("Invalid run identity")
    return {
        "runId": run_id,
        "workflow": str(run.get("name") or "unknown"),
        "headBranch": str(run.get("head_branch") or ""),
        "headSha": str(run.get("head_sha") or ""),
        "runUrl": str(run.get("html_url") or f"https://github.com/{repository}/actions/runs/{run_id}"),
        "latestAttempt": attempt,
        "latestStatus": str(run.get("status") or ""),
        "latestConclusion": run.get("conclusion"),
    }


def _copied_execution(earlier: dict[str, Any], current: dict[str, Any]) -> bool:
    if earlier["jobId"] == current["jobId"]:
        return True
    timestamps = ("startedAt", "completedAt")
    return all(
        earlier[field] is not None and earlier[field] == current[field]
        for field in timestamps
    )


def analyze_run(
    repository: str,
    run: dict[str, Any],
    attempts: list[tuple[dict[str, Any], list[dict[str, Any]]]],
) -> dict[str, Any]:
    identity = _run_identity(run, repository)
    transitions: list[dict[str, Any]] = []
    warnings: list[str] = []
    previous: dict[str, dict[str, Any]] = {}
    jobs_seen = 0
    for attempt_payload, jobs in sorted(attempts, key=lambda value: value[0]["run_attempt"]):
        attempt = attempt_payload["run_attempt"]
        by_name: dict[str, list[dict[str, Any]]] = {}
        for job in jobs:
            if not isinstance(job, dict) or not isinstance(job.get("id"), int) or not isinstance(job.get("name"), str):
                raise FlakeWatchError(f"Invalid job in run {identity['runId']} attempt {attempt}")
            by_name.setdefault(job["name"], []).append(job)
            jobs_seen += 1
        ambiguous = {name for name, items in by_name.items() if len({item["id"] for item in items}) > 1}
        for name in sorted(ambiguous):
            warnings.append(f"Ambiguous duplicate job name {name!r} in attempt {attempt}; transitions skipped")
        for name, items in sorted(by_name.items()):
            if name in ambiguous:
                continue
            job = items[0]
            conclusion = job.get("conclusion")
            if conclusion not in EXECUTION_CONCLUSIONS:
                continue
            current = {
                "jobId": job["id"],
                "jobUrl": str(job.get("html_url") or ""),
                "attempt": attempt,
                "conclusion": conclusion,
                "startedAt": job.get("started_at"),
                "completedAt": job.get("completed_at"),
            }
            earlier = previous.get(name)
            if earlier is not None and _copied_execution(earlier, current):
                if earlier["conclusion"] != current["conclusion"]:
                    warnings.append(f"Copied job {name!r} changed conclusion in attempt {attempt}")
                continue
            if earlier is not None:
                transition = {
                    **identity,
                    "jobName": name,
                    "previousAttempt": earlier["attempt"],
                    "attempt": attempt,
                    "previousJobId": earlier["jobId"],
                    "jobId": current["jobId"],
                    "previousJobUrl": earlier["jobUrl"],
                    "jobUrl": current["jobUrl"],
                    "previousConclusion": earlier["conclusion"],
                    "conclusion": conclusion,
                    "rerunAfterSuccess": earlier["conclusion"] == "success",
                    "failureAfterSuccess": earlier["conclusion"] == "success" and conclusion in FAILURE_CONCLUSIONS,
                    "successAfterFailure": earlier["conclusion"] in FAILURE_CONCLUSIONS and conclusion == "success",
                }
                transitions.append(transition)
            previous[name] = current
    findings = [
        item
        for item in transitions
        if item["rerunAfterSuccess"] or item["failureAfterSuccess"] or item["successAfterFailure"]
    ]
    return {
        **identity,
        "attemptsInspected": len(attempts),
        "jobsInspected": jobs_seen,
        "transitions": transitions,
        "findings": findings,
        "warnings": warnings,
    }


def build_report(
    repository: str,
    runs: list[dict[str, Any]],
    reported_total: int,
    analyses: list[dict[str, Any]],
    since: datetime,
    now: datetime,
) -> dict[str, Any]:
    transitions = [item for analysis in analyses for item in analysis["transitions"]]
    findings = [item for analysis in analyses for item in analysis["findings"]]
    warnings = [warning for analysis in analyses for warning in analysis["warnings"]]
    return {
        "schema": "drm.flake-watch.v1",
        "status": "OK",
        "repository": repository,
        "generatedAt": _iso(now),
        "window": {"start": _iso(since), "end": _iso(now), "days": 7},
        "coverage": {
            "reportedTotalRuns": reported_total,
            "scannedRuns": len(runs),
            "rerunCandidateRuns": sum(int(run.get("run_attempt", 1)) > 1 for run in runs),
            "inspectedRerunRuns": len(analyses),
            "attemptsInspected": sum(item["attemptsInspected"] for item in analyses),
            "jobsInspected": sum(item["jobsInspected"] for item in analyses),
            "truncated": False,
        },
        "counts": {
            "transitions": len(transitions),
            "findings": len(findings),
            "rerunAfterSuccess": sum(item["rerunAfterSuccess"] for item in transitions),
            "failureAfterSuccess": sum(item["failureAfterSuccess"] for item in transitions),
            "successAfterFailure": sum(item["successAfterFailure"] for item in transitions),
        },
        "rerunRuns": analyses,
        "findings": findings,
        "warnings": warnings,
        "interpretation": "Job-attempt signals only; infrastructure, cancellation and manual reruns require review. Not proof of a flaky test.",
    }


def render_markdown(report: dict[str, Any]) -> str:
    coverage = report["coverage"]
    counts = report["counts"]
    lines = [
        "# Flake-watch — 7 days",
        "",
        f"- **Generated:** {report['generatedAt']}",
        f"- **Window:** {report['window']['start']} → {report['window']['end']}",
        "",
        f"Scanned **{coverage['scannedRuns']}** of **{coverage['reportedTotalRuns']}** reported runs; inspected **{coverage['inspectedRerunRuns']}** rerun runs, **{coverage['attemptsInspected']}** attempts and **{coverage['jobsInspected']}** jobs. Truncated: **{coverage['truncated']}**.",
        "",
        f"Findings: **{counts['findings']}**; rerun after success: **{counts['rerunAfterSuccess']}**; failure after success: **{counts['failureAfterSuccess']}**; success after failure: **{counts['successAfterFailure']}**.",
        "",
        "Same-id or identical-timestamp copied jobs and skipped/in-progress jobs are not executions. Signals are not automatic proof of test flakiness; manual and infrastructure reruns require review.",
        "",
        "## Findings",
        "",
    ]
    if report["findings"]:
        lines.extend(["| Workflow / run | Job | Transition | Previous | Current | Flags |", "| --- | --- | --- | --- | --- | --- |"])
        for item in report["findings"]:
            flags = ", ".join(name for name in ("rerunAfterSuccess", "failureAfterSuccess", "successAfterFailure") if item[name])
            run = f"[{item['workflow']} #{item['runId']}]({item['runUrl']})"
            transition = f"attempt {item['previousAttempt']} → {item['attempt']}"
            lines.append(f"| {run} | `{item['jobName']}` | {transition} | {item['previousConclusion']} | {item['conclusion']} | {flags} |")
    else:
        lines.append("No job-level rerun/failure transitions detected in the inspected rerun runs.")
    if report["warnings"]:
        lines.extend(["", "## Warnings", ""])
        lines.extend(f"- {warning}" for warning in report["warnings"])
    lines.append("")
    return "\n".join(lines)


def generate(
    repository: str,
    now: datetime,
    days: int,
    max_runs: int,
    max_rerun_runs: int,
    max_attempts: int,
    runner: Callable[..., subprocess.CompletedProcess] | None = None,
) -> dict[str, Any]:
    if not REPOSITORY.fullmatch(repository):
        raise FlakeWatchError("Repository must use owner/name form")
    if days != 7:
        raise FlakeWatchError("Flake-watch window is fixed to 7 days")
    since = now - timedelta(days=days)
    runs: list[dict[str, Any]] = []
    reported_total = 0
    seen: set[int] = set()
    for index in range(days):
        start = since + timedelta(days=index)
        end = since + timedelta(days=index + 1)
        slice_runs, slice_total = fetch_runs(repository, start, max_runs, runner, end)
        reported_total += slice_total
        for item in slice_runs:
            if item["id"] in seen:
                reported_total -= 1
                continue
            seen.add(item["id"])
            runs.append(item)
    candidates = [run for run in runs if run["run_attempt"] > 1]
    if len(candidates) > max_rerun_runs:
        raise FlakeWatchError(f"Rerun candidate count {len(candidates)} exceeds safety cap {max_rerun_runs}")
    analyses: list[dict[str, Any]] = []
    for run in candidates:
        run_id = run["id"]
        latest = run["run_attempt"]
        if latest > max_attempts:
            raise FlakeWatchError(f"Run {run_id} has {latest} attempts, above safety cap {max_attempts}")
        attempts: list[tuple[dict[str, Any], list[dict[str, Any]]]] = []
        for attempt in range(1, latest + 1):
            payload = fetch_attempt(repository, run_id, attempt, runner)
            jobs = fetch_jobs(repository, run_id, attempt, runner)
            attempts.append((payload, jobs))
        analyses.append(analyze_run(repository, run, attempts))
    return build_report(repository, runs, reported_total, analyses, since, now)


def _write(path: Path, content: str) -> None:
    if path.is_symlink() or path.parent.is_symlink() or not path.parent.is_dir():
        raise FlakeWatchError(f"Unsafe output path: {path}")
    path.write_text(content, encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repository", required=True)
    parser.add_argument("--output-json", type=Path, required=True)
    parser.add_argument("--output-md", type=Path, required=True)
    parser.add_argument("--summary", type=Path)
    parser.add_argument("--now")
    parser.add_argument("--max-runs", type=int, default=2000)
    parser.add_argument("--max-rerun-runs", type=int, default=100)
    parser.add_argument("--max-attempts", type=int, default=20)
    args = parser.parse_args(argv)
    try:
        now = _time(args.now, "now") if args.now else datetime.now(timezone.utc)
        report = generate(args.repository, now, 7, args.max_runs, args.max_rerun_runs, args.max_attempts)
        markdown = render_markdown(report)
        _write(args.output_json, json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n")
        _write(args.output_md, markdown)
        if args.summary:
            with args.summary.open("a", encoding="utf-8") as stream:
                stream.write(markdown)
        print(f"Flake-watch: runs={report['coverage']['scannedRuns']}; rerunRuns={report['coverage']['inspectedRerunRuns']}; findings={report['counts']['findings']}")
        return 0
    except (FlakeWatchError, OSError, subprocess.TimeoutExpired) as error:
        print(f"Flake-watch failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
