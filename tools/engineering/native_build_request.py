"""drm.native-build-request.v2 — schema validation, source resolution, dry-run plan echo.

Design: docs/engineering/NATIVE_BUILD_REQUEST_v2.md (#354 / Builder #45).
This module NEVER compiles, NEVER writes to the source tree or Cargo registry,
NEVER publishes, and NEVER issues a launch permit. Receipts stay
CANDIDATE_UNVERIFIED / launchAuthorized=false.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import uuid
from pathlib import Path

REQUEST_SCHEMA = "drm.native-build-request.v2"
PLAN_SCHEMA = "drm.native-build-plan.v2"
SOURCE_KINDS = ("release-tag", "commit", "branch-head")
TEST_MODES = ("full", "smoke", "off")
BUILD_MODES = ("dry-run", "build")
BUDGET_BYTES = 49_901_568
ASSETS_DECL = "7 runtime + 1 shader pack"
HEX40 = re.compile(r"[0-9a-f]{40}\Z")
IMMUTABLE_KINDS = ("release-tag", "commit")


class RequestError(ValueError):
    pass


def _exact_keys(value: dict, keys: set[str], what: str) -> None:
    if not isinstance(value, dict) or set(value) != keys:
        raise RequestError(f"{what}: expected exactly keys {sorted(keys)}")


def parse_request(value: object) -> dict:
    if not isinstance(value, dict):
        raise RequestError("request: not an object")
    _exact_keys(value, {"schema", "requestId", "source", "scope", "tests", "mode", "outputs"}, "request")
    req = value
    if req["schema"] != REQUEST_SCHEMA:
        raise RequestError("request.schema: unsupported schema")
    try:
        uuid.UUID(str(req["requestId"]))
    except (ValueError, AttributeError, TypeError):
        raise RequestError("request.requestId: not a UUID")
    src = req["source"]
    _exact_keys(src, {"kind", "value", "resolvedSha", "immutability"}, "request.source")
    if src["kind"] not in SOURCE_KINDS:
        raise RequestError("request.source.kind: unknown kind")
    if not isinstance(src["value"], str) or not src["value"]:
        raise RequestError("request.source.value: empty")
    if not isinstance(src["resolvedSha"], str) or not HEX40.match(src["resolvedSha"]):
        raise RequestError("request.source.resolvedSha: expected 40-hex SHA-1")
    expected_imm = "read-only" if src["kind"] in IMMUTABLE_KINDS else "snapshot-at-request-time"
    if src["immutability"] != expected_imm:
        raise RequestError(f"request.source.immutability: {src['kind']} requires {expected_imm}")
    scope = req["scope"]
    _exact_keys(scope, {"components", "note"}, "request.scope")
    if scope["components"] != ["runtime-shader-group"]:
        raise RequestError("request.scope.components: only runtime-shader-group is allowed")
    if req["tests"] not in TEST_MODES:
        raise RequestError("request.tests: expected full|smoke|off")
    if req["mode"] not in BUILD_MODES:
        raise RequestError("request.mode: expected dry-run|build")
    outputs = req["outputs"]
    _exact_keys(outputs, {"budgetBytes", "assets"}, "request.outputs")
    if outputs["budgetBytes"] != BUDGET_BYTES:
        raise RequestError("request.outputs.budgetBytes: must stay 49901568")
    if outputs["assets"] != ASSETS_DECL:
        raise RequestError("request.outputs.assets: must stay '7 runtime + 1 shader pack'")
    return req


def load_request_file(path: Path) -> dict:
    raw = path.read_text(encoding="utf-8")
    if len(raw) > 65536:
        raise RequestError("request file too large")
    try:
        return parse_request(json.loads(raw))
    except json.JSONDecodeError as exc:
        raise RequestError(f"request file: invalid JSON: {exc}") from exc


def _git(repo: Path, *args: str) -> str:
    out = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)
    if out.returncode != 0:
        raise RequestError(f"git {' '.join(args)}: {out.stderr.strip()}")
    return out.stdout.strip()


def resolve_source(request: dict, repo: Path) -> str:
    """Resolve source to a commit SHA. release-tag/commit are immutable: resolved must equal resolvedSha."""
    src = request["source"]
    if src["kind"] == "release-tag":
        ref = f"refs/tags/{src['value']}"
    elif src["kind"] == "commit":
        ref = src["value"]
    else:
        ref = f"refs/heads/{src['value']}"
    resolved = _git(repo, "rev-parse", "--verify", f"{ref}^{{commit}}")
    if not HEX40.match(resolved):
        raise RequestError("resolve: not a commit SHA")
    if src["kind"] in IMMUTABLE_KINDS and resolved != src["resolvedSha"]:
        raise RequestError("resolve: immutable source mismatch — tag/commit moved or SHA wrong")
    return resolved


def emit_plan(request: dict, resolved_sha: str, repo: Path) -> dict:
    """Dry-run plan echo. Never executes a compiler; executionAllowed is always False."""
    parse_request(request)
    return {
        "schema": PLAN_SCHEMA,
        "status": "PLAN_ONLY_NOT_RUN",
        "executionAllowed": False,
        "trust": "CANDIDATE_UNVERIFIED",
        "launchAuthorized": False,
        "request": request,
        "resolved": {"kind": request["source"]["kind"], "value": request["source"]["value"], "sha": resolved_sha},
        "repoHead": _git(repo, "rev-parse", "HEAD"),
        "budgetBytes": BUDGET_BYTES,
        "assets": ASSETS_DECL,
        "coupling": "runtime-and-shader-must-be-built-as-one-compatible-group",
        "testMatrix": {
            "full": ["contract-schema", "pe-import", "shader-pack", "hermetic-worker-compile"],
            "smoke": ["contract-schema", "hermetic-worker-compile-cpu-only"],
            "off": [],
        }[request["tests"]],
        "hermeticIsolation": {
            "source": "read-only-clean-checkout",
            "writeScope": "isolated-directories-only",
            "network": "disabled",
            "symlinks": "rejected",
        },
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)
    v = sub.add_parser("validate", help="Validate a build-request JSON; no git, no writes")
    v.add_argument("--request", required=True, type=Path)
    r = sub.add_parser("resolve", help="Resolve source ref to commit SHA (immutability enforced)")
    r.add_argument("--request", required=True, type=Path)
    r.add_argument("--repo", required=True, type=Path)
    p = sub.add_parser("plan", help="Emit dry-run plan echo; DOES NOT build")
    p.add_argument("--request", required=True, type=Path)
    p.add_argument("--repo", required=True, type=Path)
    args = parser.parse_args(argv)
    try:
        req = load_request_file(args.request)
        if args.cmd == "validate":
            print(json.dumps({"schema": REQUEST_SCHEMA, "status": "VALID"}, ensure_ascii=False))
            return 0
        resolved = resolve_source(req, args.repo)
        if args.cmd == "resolve":
            print(json.dumps({"resolvedSha": resolved}, ensure_ascii=False))
            return 0
        print(json.dumps(emit_plan(req, resolved, args.repo), indent=2, ensure_ascii=False))
        return 0
    except RequestError as exc:
        print(f"ERROR: {exc}", file=__import__("sys").stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
