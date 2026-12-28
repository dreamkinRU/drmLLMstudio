#!/usr/bin/env python3
"""Scan changed files with local Semgrep rules and report high-severity findings."""
from __future__ import annotations

import argparse
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys
from typing import Any

SHA40 = re.compile(r"[0-9a-fA-F]{40}\Z")
HIGH_SEVERITIES = {"ERROR"}


class ScanError(RuntimeError):
    pass


def changed_files(repo: Path, base: str, head: str) -> list[str]:
    if not SHA40.fullmatch(base) or not SHA40.fullmatch(head):
        raise ScanError("Base and head must be exact 40-hex commit SHA values")
    result = subprocess.run(
        ["git", "-C", str(repo), "diff", "--name-only", "--diff-filter=ACMR", "-z", f"{base}...{head}", "--"],
        check=False,
        capture_output=True,
        text=True,
        timeout=30,
    )
    if result.returncode != 0:
        raise ScanError(result.stderr.strip() or "git diff failed")
    selected: list[str] = []
    for value in result.stdout.split("\0"):
        if not value:
            continue
        path = PurePosixPath(value)
        if path.is_absolute() or ".." in path.parts:
            raise ScanError(f"Unsafe changed path: {value}")
        candidate = repo.joinpath(*path.parts)
        if candidate.is_symlink() or not candidate.is_file():
            continue
        if candidate.stat().st_size > 1024 * 1024:
            raise ScanError(f"Changed file exceeds 1 MiB scan limit: {value}")
        selected.append(path.as_posix())
    return sorted(selected)


def normalize(payload: dict[str, Any], files: list[str], returncode: int) -> dict[str, Any]:
    findings: list[dict[str, Any]] = []
    for item in payload.get("results", []):
        extra = item.get("extra") or {}
        findings.append(
            {
                "checkId": str(item.get("check_id") or "unknown"),
                "severity": str(extra.get("severity") or "INFO").upper(),
                "path": str(item.get("path") or "unknown"),
                "startLine": int((item.get("start") or {}).get("line") or 0),
                "endLine": int((item.get("end") or {}).get("line") or 0),
                "message": str(extra.get("message") or item.get("check_id") or "Semgrep finding"),
            }
        )
    errors = [str(item) for item in payload.get("errors", [])]
    if returncode != 0:
        errors.append(f"Semgrep exited with status {returncode}")
    high = sum(item["severity"] in HIGH_SEVERITIES for item in findings)
    status = "ERROR" if errors else "FAIL" if high else "PASS"
    return {
        "schema": "drm.semgrep-lite.v1",
        "status": status,
        "changedFiles": files,
        "findings": findings,
        "errors": errors,
        "highSeverityCount": high,
    }


def _cell(value: object) -> str:
    return str(value).replace("|", "\\|").replace("\r", " ").replace("\n", " ")


def render_summary(report: dict[str, Any]) -> str:
    lines = [
        "## Semgrep-lite diff scan",
        "",
        f"Status: **{report['status']}**; changed files: **{len(report['changedFiles'])}**; high severity: **{report['highSeverityCount']}**.",
        "",
    ]
    findings = report["findings"]
    if findings:
        lines.extend(["| Severity | Rule | Location | Finding |", "| --- | --- | --- | --- |"])
        for item in findings:
            location = f"{item['path']}:{item['startLine']}"
            lines.append(f"| {_cell(item['severity'])} | {_cell(item['checkId'])} | `{_cell(location)}` | {_cell(item['message'])} |")
    else:
        lines.append("No findings in changed files.")
    if report["errors"]:
        lines.extend(["", "### Scan errors", ""])
        lines.extend(f"- {_cell(error)}" for error in report["errors"])
    lines.extend(["", "Only `ERROR` findings fail the job. Scan errors fail closed.", ""])
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", required=True)
    parser.add_argument("--rules", default=".github/semgrep/rules.yml")
    parser.add_argument("--scanner", default=str(Path(sys.executable).with_name("semgrep")))
    parser.add_argument("--output", type=Path)
    parser.add_argument("--summary", type=Path)
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args(argv)
    try:
        files = changed_files(args.repo.resolve(), args.base, args.head)
        if files:
            command = [
                args.scanner,
                "scan",
                "--config",
                args.rules,
                "--json",
                "--metrics=off",
                "--",
                *files,
            ]
            result = subprocess.run(
                command,
                cwd=args.repo,
                check=False,
                capture_output=True,
                text=True,
                timeout=args.timeout,
            )
            try:
                payload = json.loads(result.stdout)
            except json.JSONDecodeError as error:
                raise ScanError(f"Semgrep JSON unavailable: {error}; stderr={result.stderr[-2000:]}") from error
            report = normalize(payload, files, result.returncode)
        else:
            report = normalize({}, [], 0)
        encoded = json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n"
        if args.output:
            args.output.write_text(encoded, encoding="utf-8")
        summary = render_summary(report)
        if args.summary:
            with args.summary.open("a", encoding="utf-8") as stream:
                stream.write(summary)
        print(summary, end="")
        if report["status"] == "ERROR":
            return 2
        return 1 if report["status"] == "FAIL" else 0
    except (ScanError, OSError, subprocess.TimeoutExpired) as error:
        print(f"Semgrep-lite scan error: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
