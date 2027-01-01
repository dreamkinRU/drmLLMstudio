"""Route changed paths to lightweight or full CI and run lightweight checks."""
from __future__ import annotations

import argparse
import ast
import json
import re
import subprocess
import sys
from pathlib import Path, PurePosixPath
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parents[2]
DOC_SUFFIXES = {".md", ".markdown", ".rst"}
DOC_PREFIXES = ("docs/", ".github/ISSUE_TEMPLATE/")
SECURITY_PREFIXES = (
    "crates/drm-policy/",
    "tools/sandbox-compat/",
    "docs/quality/",
    "docs/engineering/R1",
)
RELEASE_PREFIXES = ("docs/releases/",)
RELEASE_FILES = {
    "apps/desktop/src-tauri/tauri.conf.json",
    ".github/workflows/rc-candidate.yml",
    ".github/workflows/stable-rc-dry-run.yml",
    ".github/workflows/stable-rc-publish.yml",
    "tools/engineering/rc_release.py",
}
SENSITIVE_PREFIXES = SECURITY_PREFIXES + RELEASE_PREFIXES + (
    ".github/ci/",
    ".github/workflows/",
    "apps/desktop/src-tauri/",
    "crates/",
    "packages/contracts/",
    "tools/engineering/",
    "tools/llama-native/",
)
SENSITIVE_FILES = {"Cargo.toml", "Cargo.lock", "apps/desktop/package-lock.json"}
LINK_PATTERN = re.compile(r"(?<!!)\[[^\]]*\]\(([^)]+)\)")


class CheckFailure(RuntimeError):
    pass


def normalize_path(path: str) -> str:
    normalized = path.replace("\\", "/")
    return normalized[2:] if normalized.startswith("./") else normalized


def is_documentation(path: str) -> bool:
    normalized = normalize_path(path)
    return normalized.startswith(DOC_PREFIXES) or PurePosixPath(normalized).suffix.lower() in DOC_SUFFIXES


def has_sensitive_path(path: str) -> bool:
    normalized = normalize_path(path)
    return normalized.startswith(SENSITIVE_PREFIXES) or normalized in SENSITIVE_FILES or PurePosixPath(normalized).name in {"Cargo.toml", "Cargo.lock"}


def has_security_path(path: str) -> bool:
    normalized = normalize_path(path)
    return normalized.startswith(SECURITY_PREFIXES) or any(token in normalized.lower() for token in ("/security/", "/trust", "/acl", "/drmf"))


def has_release_path(path: str) -> bool:
    normalized = normalize_path(path)
    return normalized.startswith(RELEASE_PREFIXES) or normalized in RELEASE_FILES


UI_ONLY_PREFIXES = ("apps/desktop/src/", "packages/visual/")
UI_ONLY_FILES = {"docs/block-editor-demo.html"}


def is_theme_path(path: str) -> bool:
    return PurePosixPath(normalize_path(path)).name == "style.css"


def is_ui_only_path(path: str) -> bool:
    normalized = normalize_path(path)
    return normalized.startswith(UI_ONLY_PREFIXES) or normalized in UI_ONLY_FILES


def route(
    full: bool,
    classification: str,
    dod: str,
    security: bool,
    release: bool,
    reason: str,
    native: bool | None = None,
) -> dict[str, object]:
    return {
        "full": full,
        "class": classification,
        "dod": dod,
        "security": security,
        "release": release,
        "reason": reason,
        "native": full if native is None else native,
    }


def classify_paths(paths: list[str] | None, labels: set[str], event_name: str) -> dict[str, object]:
    if event_name == "workflow_dispatch":
        return route(True, "full", "standard", False, False, "manual")
    if paths is None:
        return route(True, "full", "standard", False, False, "unknown-diff")
    if not paths:
        return route(True, "full", "standard", False, False, "no-changes")
    security = any(has_security_path(path) for path in paths)
    release = any(has_release_path(path) for path in paths)
    sensitive = any(has_sensitive_path(path) for path in paths)
    strict = security or release
    if all(is_documentation(path) for path in paths):
        return route(False, "docs", "strict" if strict else "lite", security, release, "docs-only", native=False)
    theme_only = (
        any(is_theme_path(path) for path in paths)
        and all(is_documentation(path) or is_theme_path(path) for path in paths)
        and not sensitive
        and not strict
    )
    if theme_only:
        return route(True, "full", "standard", False, False, "theme-browser-only", native=False)
    ui_only = (
        any(is_ui_only_path(path) for path in paths)
        and all(is_documentation(path) or is_ui_only_path(path) for path in paths)
        and not sensitive
        and not strict
    )
    if ui_only:
        return route(True, "full", "standard", False, False, "ui-only-browser-no-native", native=False)
    if "small" in labels and not sensitive and not strict:
        return route(False, "small", "lite", False, False, "small-label", native=False)
    return route(True, "full", "strict" if strict else "standard", security, release, "full-ci")


def load_labels(event_path: str) -> set[str]:
    if not event_path:
        return set()
    try:
        event = json.loads(Path(event_path).read_text(encoding="utf-8"))
        return {label.get("name", "") for label in event.get("pull_request", {}).get("labels", []) if isinstance(label, dict)}
    except (OSError, ValueError, TypeError) as error:
        print(f"Scope event read failed; small label ignored: {error}", file=sys.stderr)
        return set()


def changed_files(event_name: str, base: str, head: str) -> list[str] | None:
    if event_name not in {"pull_request", "push"}:
        return []
    if not head:
        return None
    if event_name == "pull_request":
        if not base:
            return None
        command = ["git", "diff", "--name-only", "--diff-filter=ACMRD", f"{base}...{head}"]
    elif base and set(base) != {"0"}:
        command = ["git", "diff", "--name-only", "--diff-filter=ACMRD", f"{base}..{head}"]
    else:
        command = ["git", "diff-tree", "--root", "--no-commit-id", "--name-only", "-r", head]
    result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
    if result.returncode != 0:
        print(f"Scope diff unavailable; failing closed to full CI: {result.stderr.strip()}", file=sys.stderr)
        return None
    return sorted({line.strip() for line in result.stdout.splitlines() if line.strip()})


def output_value(value: object) -> str:
    return str(value).lower() if isinstance(value, bool) else str(value)


def write_outputs(result: dict[str, object], output: str) -> None:
    lines = [f"{key}={output_value(value)}" for key, value in result.items()]
    if output:
        with Path(output).open("a", encoding="utf-8") as stream:
            stream.write("\n".join(lines) + "\n")
    print("Scope: " + " ".join(lines))


def run_checked(command: list[str]) -> None:
    result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
    if result.stdout:
        print(result.stdout, end="")
    if result.stderr:
        print(result.stderr, end="", file=sys.stderr)
    if result.returncode != 0:
        raise CheckFailure(f"Command failed ({result.returncode}): {' '.join(command)}")


def validate_markdown_links(path: Path, root: Path = ROOT) -> None:
    text = path.read_text(encoding="utf-8")
    for match in LINK_PATTERN.finditer(text):
        destination = match.group(1).strip()
        if destination.startswith("<") and ">" in destination:
            destination = destination[1:destination.index(">")]
        elif destination:
            destination = destination.split()[0]
        if not destination or destination.startswith(("http://", "https://", "mailto:", "data:", "#")):
            continue
        destination = unquote(destination.split("#", 1)[0].split("?", 1)[0])
        if not destination:
            continue
        target = (path.parent / destination).resolve()
        try:
            target.relative_to(root.resolve())
        except ValueError as error:
            raise CheckFailure(f"Markdown link leaves repository: {path}: {destination}") from error
        if not target.exists():
            raise CheckFailure(f"Broken Markdown link: {path}: {destination}")


def diff_range(event_name: str, base: str, head: str) -> str | None:
    if event_name == "pull_request" and base and head:
        return f"{base}...{head}"
    if event_name == "push" and base and head and set(base) != {"0"}:
        return f"{base}..{head}"
    return None


def verify_lightweight(paths: list[str], event_name: str, base: str, head: str, classification: str) -> None:
    selected_range = diff_range(event_name, base, head)
    if selected_range:
        run_checked(["git", "diff", "--check", selected_range])
    for relative in paths:
        path = ROOT / relative
        if not path.is_file():
            continue
        suffix = path.suffix.lower()
        if suffix == ".py":
            ast.parse(path.read_text(encoding="utf-8"), filename=relative)
        elif suffix == ".json":
            json.loads(path.read_text(encoding="utf-8"))
        elif suffix in {".js", ".mjs", ".cjs"}:
            run_checked(["node", "--check", str(path)])
        elif suffix in {".md", ".markdown"}:
            validate_markdown_links(path)
        if suffix == ".py" and path.name.startswith("test_"):
            parent = path.parent.relative_to(ROOT)
            run_checked([sys.executable, "-m", "unittest", "discover", "-s", str(parent), "-p", path.name])
    if classification == "small":
        run_checked([sys.executable, "scripts/check_core_architecture.py"])
        run_checked([sys.executable, "scripts/check_frontend_architecture.py"])
        run_checked(["node", "scripts/check-no-tauri-imports.mjs"])
        run_checked([sys.executable, "tools/engineering/test_desktop_ipc_contract.py"])
    print(f"Lightweight checks PASS: class={classification}, files={len(paths)}")


def evaluate(args: argparse.Namespace) -> tuple[dict[str, object], list[str] | None]:
    paths = changed_files(args.event_name, args.base, args.head)
    result = classify_paths(paths, load_labels(args.event_path), args.event_name)
    write_outputs(result, args.output)
    return result, paths


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    subparsers = parser.add_subparsers(dest="command", required=True)
    for name in ("classify", "run"):
        subparser = subparsers.add_parser(name)
        subparser.add_argument("--event-name", required=True)
        subparser.add_argument("--event-path", default="")
        subparser.add_argument("--base", default="")
        subparser.add_argument("--head", default="")
        subparser.add_argument("--output", default="")
    args = parser.parse_args(argv)
    try:
        result, paths = evaluate(args)
        if args.command == "run" and not result["full"]:
            verify_lightweight(paths or [], args.event_name, args.base, args.head, str(result["class"]))
        elif args.command == "run":
            print("Full CI required; lightweight checks NOT APPLICABLE")
        return 0
    except (CheckFailure, OSError, ValueError, SyntaxError, json.JSONDecodeError) as error:
        print(f"Scope gate FAIL: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
