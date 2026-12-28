#!/usr/bin/env python3
"""Generate machine-readable and Markdown release diffs from GitHub compare API."""
from __future__ import annotations

import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import re
import subprocess
import sys
from typing import Any, Callable

REPOSITORY = re.compile(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+\Z")
TAG = re.compile(r"v[0-9]+\.[0-9]+\.[0-9]+\Z")
SHA40 = re.compile(r"[0-9a-f]{40}\Z")
MERGE_PR = re.compile(r"Merge pull request #([0-9]+) from\s", re.IGNORECASE)
SQUASH_PR = re.compile(r"\(#([0-9]+)\)")
VERSION_LINE = re.compile(r'(?m)^([+-])(?![+-])\s*(?:"version"\s*:|version\s*=)\s*"([^"]+)"')
VERSION_FILES = {
    "apps/desktop/src-tauri/tauri.conf.json",
    "apps/desktop/package.json",
    "apps/desktop/src-tauri/Cargo.toml",
}


class ReleaseDiffError(RuntimeError):
    pass


def _runner(runner: Callable[..., subprocess.CompletedProcess] | None) -> Callable[..., subprocess.CompletedProcess]:
    return runner or subprocess.run


def _api(repository: str, endpoint: str, runner: Callable[..., subprocess.CompletedProcess] | None) -> dict[str, Any]:
    result = _runner(runner)(
        ["gh", "api", f"repos/{repository}/{endpoint}"],
        check=False,
        capture_output=True,
        text=True,
        timeout=60,
    )
    if result.returncode != 0:
        raise ReleaseDiffError(result.stderr.strip() or f"gh api failed: {endpoint}")
    try:
        payload = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise ReleaseDiffError(f"Invalid GitHub JSON for {endpoint}: {error}") from error
    if not isinstance(payload, dict):
        raise ReleaseDiffError(f"GitHub response for {endpoint} is not an object")
    return payload


def resolve_tag(repository: str, tag: str, runner: Callable[..., subprocess.CompletedProcess] | None = None) -> str:
    if not TAG.fullmatch(tag):
        raise ReleaseDiffError(f"Invalid release tag: {tag}")
    payload = _api(repository, f"git/ref/tags/{tag}", runner)
    obj = payload.get("object")
    for _ in range(5):
        if not isinstance(obj, dict) or not isinstance(obj.get("sha"), str) or not SHA40.fullmatch(obj["sha"]):
            raise ReleaseDiffError(f"Invalid tag object for {tag}")
        if obj.get("type") == "commit":
            return obj["sha"]
        if obj.get("type") != "tag":
            raise ReleaseDiffError(f"Unsupported tag object type for {tag}: {obj.get('type')}")
        payload = _api(repository, f"git/tags/{obj['sha']}", runner)
        obj = payload.get("object")
    raise ReleaseDiffError(f"Annotated tag chain is too deep for {tag}")


def pull_requests(message: str) -> list[int]:
    numbers = {int(value) for value in MERGE_PR.findall(message)}
    numbers.update(int(value) for value in SQUASH_PR.findall(message))
    return sorted(numbers)


def version_changes(files: list[dict[str, Any]]) -> list[dict[str, str]]:
    changes: list[dict[str, str]] = []
    for item in files:
        name = item.get("filename")
        if name not in VERSION_FILES:
            continue
        patch = item.get("patch")
        if not isinstance(patch, str):
            raise ReleaseDiffError(f"Version file patch is unavailable: {name}")
        removed = [value for sign, value in VERSION_LINE.findall(patch) if sign == "-"]
        added = [value for sign, value in VERSION_LINE.findall(patch) if sign == "+"]
        if len(removed) != 1 or len(added) != 1:
            raise ReleaseDiffError(f"Expected one removed and one added version in {name}")
        changes.append({"file": name, "from": removed[0], "to": added[0]})
    return changes


def build_report(
    repository: str,
    base_tag: str,
    head_tag: str,
    base_sha: str,
    head_sha: str,
    payload: dict[str, Any],
    generated_at: datetime,
) -> dict[str, Any]:
    if not REPOSITORY.fullmatch(repository) or not TAG.fullmatch(base_tag) or not TAG.fullmatch(head_tag):
        raise ReleaseDiffError("Invalid repository or release tag")
    if not SHA40.fullmatch(base_sha) or not SHA40.fullmatch(head_sha):
        raise ReleaseDiffError("Tag resolution did not produce exact commit SHA values")
    raw_commits = payload.get("commits")
    raw_files = payload.get("files")
    total_commits = payload.get("total_commits")
    if not isinstance(raw_commits, list) or not isinstance(raw_files, list) or not isinstance(total_commits, int):
        raise ReleaseDiffError("Incomplete compare response")
    if total_commits != len(raw_commits):
        raise ReleaseDiffError(f"Compare commit response is truncated: {len(raw_commits)}/{total_commits}")
    if len(raw_files) >= 300:
        raise ReleaseDiffError("Compare file response reached the 300-file boundary; narrow the release range")
    base_commit = payload.get("base_commit")
    if not isinstance(base_commit, dict) or base_commit.get("sha") != base_sha:
        raise ReleaseDiffError("Compare base commit does not match the resolved base tag")
    if raw_commits:
        last = raw_commits[-1]
        if not isinstance(last, dict) or last.get("sha") != head_sha:
            raise ReleaseDiffError("Compare head commit does not match the resolved head tag")
    commits: list[dict[str, Any]] = []
    pr_map: dict[int, dict[str, Any]] = {}
    for item in raw_commits:
        if not isinstance(item, dict) or not isinstance(item.get("sha"), str) or not SHA40.fullmatch(item["sha"]):
            raise ReleaseDiffError("Invalid commit in compare response")
        commit = item.get("commit")
        message = commit.get("message") if isinstance(commit, dict) else None
        if not isinstance(message, str):
            raise ReleaseDiffError(f"Commit message is missing for {item['sha']}")
        title = message.splitlines()[0]
        numbers = pull_requests(message)
        commits.append({"sha": item["sha"], "title": title, "pullRequests": numbers})
        for number in numbers:
            entry = pr_map.setdefault(number, {"number": number, "commits": [], "titles": []})
            entry["commits"].append(item["sha"])
            if title not in entry["titles"]:
                entry["titles"].append(title)
    files: list[dict[str, Any]] = []
    for item in raw_files:
        if not isinstance(item, dict):
            raise ReleaseDiffError("Invalid file in compare response")
        name = item.get("filename")
        status = item.get("status")
        if not isinstance(name, str) or not name or not isinstance(status, str):
            raise ReleaseDiffError("Invalid changed file identity")
        additions = item.get("additions")
        deletions = item.get("deletions")
        changes = item.get("changes")
        if any(not isinstance(value, int) or isinstance(value, bool) or value < 0 for value in (additions, deletions, changes)):
            raise ReleaseDiffError(f"Invalid changed file counts for {name}")
        files.append({
            "filename": name,
            "status": status,
            "additions": additions,
            "deletions": deletions,
            "changes": changes,
        })
    pull_requests_list = []
    for number in sorted(pr_map):
        entry = pr_map[number]
        pull_requests_list.append({
            "number": number,
            "url": f"https://github.com/{repository}/pull/{number}",
            "commits": entry["commits"],
            "titles": entry["titles"],
        })
    release_notes = [item["filename"] for item in files if item["filename"].startswith("docs/releases/") and item["filename"].endswith(".md")]
    return {
        "schema": "drm.release-diff.v1",
        "repository": repository,
        "generatedAt": generated_at.astimezone(timezone.utc).isoformat().replace("+00:00", "Z"),
        "base": {"tag": base_tag, "sha": base_sha},
        "head": {"tag": head_tag, "sha": head_sha},
        "compareUrl": payload.get("html_url") or f"https://github.com/{repository}/compare/{base_tag}...{head_tag}",
        "status": payload.get("status"),
        "aheadBy": payload.get("ahead_by"),
        "behindBy": payload.get("behind_by"),
        "totalCommits": total_commits,
        "pullRequests": pull_requests_list,
        "unassociatedCommits": [item for item in commits if not item["pullRequests"]],
        "commits": commits,
        "versionChanges": version_changes(raw_files),
        "releaseNotes": release_notes,
        "totals": {
            "files": len(files),
            "additions": sum(item["additions"] for item in files),
            "deletions": sum(item["deletions"] for item in files),
            "changes": sum(item["changes"] for item in files),
        },
        "files": files,
    }


def generate(
    repository: str,
    base_tag: str,
    head_tag: str,
    generated_at: datetime,
    runner: Callable[..., subprocess.CompletedProcess] | None = None,
) -> dict[str, Any]:
    if not REPOSITORY.fullmatch(repository):
        raise ReleaseDiffError("Repository must use owner/name form")
    base_sha = resolve_tag(repository, base_tag, runner)
    head_sha = resolve_tag(repository, head_tag, runner)
    payload = _api(repository, f"compare/{base_tag}...{head_tag}", runner)
    return build_report(repository, base_tag, head_tag, base_sha, head_sha, payload, generated_at)


def render_markdown(report: dict[str, Any]) -> str:
    base = report["base"]
    head = report["head"]
    totals = report["totals"]
    lines = [
        f"# Release diff {base['tag']} → {head['tag']}",
        "",
        f"- **Generated:** {report['generatedAt']}",
        f"- **Compare:** [GitHub compare]({report['compareUrl']})",
        f"- **Base:** `{base['sha']}`",
        f"- **Head:** `{head['sha']}`",
        "",
        f"Status: **{report['status']}**; commits: **{report['totalCommits']}**; files: **{totals['files']}**; additions: **{totals['additions']}**; deletions: **{totals['deletions']}**.",
        "",
        "## Versions",
        "",
    ]
    if report["versionChanges"]:
        lines.extend(["| File | From | To |", "| --- | --- | --- |"])
        for item in report["versionChanges"]:
            lines.append(f"| `{item['file']}` | {item['from']} | {item['to']} |")
    else:
        lines.append("No version-file changes detected.")
    lines.extend(["", "## Pull requests", ""])
    if report["pullRequests"]:
        lines.extend(["| PR | Commit count | Commit titles |", "| --- | ---: | --- |"])
        for item in report["pullRequests"]:
            titles = "<br>".join(item["titles"]).replace("|", "\\|")
            lines.append(f"| [#{item['number']}]({item['url']}) | {len(item['commits'])} | {titles} |")
    else:
        lines.append("No explicit merge/squash PR references detected.")
    lines.extend(["", "## Changed files", "", "| File | Status | Additions | Deletions |", "| --- | --- | ---: | ---: |"])
    for item in report["files"]:
        lines.append(f"| `{item['filename']}` | {item['status']} | {item['additions']} | {item['deletions']} |")
    lines.extend(["", "## Release notes", ""])
    lines.extend(f"- `{name}`" for name in report["releaseNotes"])
    if not report["releaseNotes"]:
        lines.append("No release-notes changes detected.")
    lines.extend(["", "## Commits without explicit PR reference", ""])
    for item in report["unassociatedCommits"]:
        lines.append(f"- `{item['sha']}` {item['title']}")
    if not report["unassociatedCommits"]:
        lines.append("None.")
    lines.append("")
    return "\n".join(lines)


def _write(path: Path, content: str) -> None:
    if path.is_symlink() or not path.parent.is_dir() or path.parent.is_symlink():
        raise ReleaseDiffError(f"Unsafe output path: {path}")
    path.write_text(content, encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repository", required=True)
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", required=True)
    parser.add_argument("--output-json", type=Path, required=True)
    parser.add_argument("--output-md", type=Path, required=True)
    parser.add_argument("--generated-at")
    args = parser.parse_args(argv)
    try:
        if args.generated_at:
            generated_at = datetime.fromisoformat(args.generated_at.replace("Z", "+00:00"))
            if generated_at.tzinfo is None:
                raise ReleaseDiffError("generated-at must include a timezone")
        else:
            generated_at = datetime.now(timezone.utc)
        report = generate(args.repository, args.base, args.head, generated_at)
        _write(args.output_json, json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n")
        _write(args.output_md, render_markdown(report))
        print(f"Release diff: {args.base}...{args.head}; PRs={len(report['pullRequests'])}; files={report['totals']['files']}")
        return 0
    except (ReleaseDiffError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        print(f"Release diff failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
