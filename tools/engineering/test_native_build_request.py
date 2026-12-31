"""Tests for drm.native-build-request.v2: positive/negative schema, immutable resolve, plan echo.
No compiler, no network, no writes outside temp dirs."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
import uuid

from native_build_request import (
    ASSETS_DECL, BUDGET_BYTES, REQUEST_SCHEMA, RequestError,
    emit_plan, load_request_file, main, parse_request, resolve_source,
)


def valid_request(kind="commit", value="", sha="", immutability="read-only"):
    return {
        "schema": REQUEST_SCHEMA,
        "requestId": str(uuid.uuid4()),
        "source": {"kind": kind, "value": value or "a" * 40, "resolvedSha": sha or "b" * 40, "immutability": immutability},
        "scope": {"components": ["runtime-shader-group"], "note": "coupled group"},
        "tests": "full",
        "mode": "dry-run",
        "outputs": {"budgetBytes": BUDGET_BYTES, "assets": ASSETS_DECL},
    }


class ParseRequestTests(unittest.TestCase):
    def test_valid_request_parses(self):
        req = parse_request(valid_request())
        self.assertEqual(req["schema"], REQUEST_SCHEMA)

    def test_rejects_bad_schema_extra_keys_enums_sha_budget(self):
        bad = valid_request()
        bad["schema"] = "drm.other.v9"
        self.assertRaises(RequestError, parse_request, bad)
        bad = valid_request(); bad["source"]["kind"] = "floating"
        self.assertRaises(RequestError, parse_request, bad)
        bad = valid_request(); bad["source"]["resolvedSha"] = "xyz"
        self.assertRaises(RequestError, parse_request, bad)
        bad = valid_request(); bad["tests"] = "some"
        self.assertRaises(RequestError, parse_request, bad)
        bad = valid_request(); bad["mode"] = "build-and-run"
        self.assertRaises(RequestError, parse_request, bad)
        bad = valid_request(); bad["outputs"]["budgetBytes"] = BUDGET_BYTES + 1
        self.assertRaises(RequestError, parse_request, bad)
        bad = valid_request(); bad["extra"] = 1
        self.assertRaises(RequestError, parse_request, bad)
        bad = valid_request(kind="branch-head", immutability="read-only")
        self.assertRaises(RequestError, parse_request, bad)
        bad = valid_request(); bad["requestId"] = "not-a-uuid"
        self.assertRaises(RequestError, parse_request, bad)

    def test_load_request_file_rejects_oversize_and_bad_json(self):
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "r.json"
            p.write_text("x" * 70000, encoding="utf-8")
            self.assertRaises(RequestError, load_request_file, p)
            p.write_text("{not json", encoding="utf-8")
            self.assertRaises(RequestError, load_request_file, p)
            p.write_text(json.dumps(valid_request()), encoding="utf-8")
            self.assertEqual(load_request_file(p)["schema"], REQUEST_SCHEMA)


class ResolveTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name)
        def git(*args):
            subprocess.run(["git", "-C", str(self.repo), *args], check=True, capture_output=True)
        git("init", "-q", "-b", "main")
        git("config", "user.email", "t@example.com")
        git("config", "user.name", "t")
        (self.repo / "f.txt").write_text("v1", encoding="utf-8")
        git("add", ".")
        git("commit", "-qm", "c1")
        self.sha = subprocess.run(["git", "-C", str(self.repo), "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
        git("tag", "v0.1.47")

    def tearDown(self):
        self.tmp.cleanup()

    def test_commit_resolve_ok_and_immutable_mismatch_fails(self):
        req = valid_request(kind="commit", value=self.sha, sha=self.sha)
        self.assertEqual(resolve_source(req, self.repo), self.sha)
        req_bad = valid_request(kind="commit", value=self.sha, sha="c" * 40)
        self.assertRaises(RequestError, resolve_source, req_bad, self.repo)

    def test_release_tag_resolve_and_branch_head_snapshot(self):
        req = valid_request(kind="release-tag", value="v0.1.47", sha=self.sha)
        self.assertEqual(resolve_source(req, self.repo), self.sha)
        req = valid_request(kind="branch-head", value="main", sha="d" * 40, immutability="snapshot-at-request-time")
        self.assertEqual(resolve_source(req, self.repo), self.sha)

    def test_unknown_ref_fails(self):
        req = valid_request(kind="branch-head", value="nope", sha="d" * 40, immutability="snapshot-at-request-time")
        self.assertRaises(RequestError, resolve_source, req, self.repo)


class PlanTests(unittest.TestCase):
    def test_plan_echo_is_dry_run_and_unverified(self):
        with tempfile.TemporaryDirectory() as td:
            repo = Path(td)
            subprocess.run(["git", "-C", str(repo), "init", "-q", "-b", "main"], check=True)
            subprocess.run(["git", "-C", str(repo), "config", "user.email", "t@example.com"], check=True)
            subprocess.run(["git", "-C", str(repo), "config", "user.name", "t"], check=True)
            (repo / "f").write_text("x", encoding="utf-8")
            subprocess.run(["git", "-C", str(repo), "add", "."], check=True)
            subprocess.run(["git", "-C", str(repo), "commit", "-qm", "c"], check=True, capture_output=True)
            sha = subprocess.run(["git", "-C", str(repo), "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
            req = valid_request(kind="commit", value=sha, sha=sha)
            req["tests"] = "off"
            plan = emit_plan(req, sha, repo)
            self.assertEqual(plan["status"], "PLAN_ONLY_NOT_RUN")
            self.assertFalse(plan["executionAllowed"])
            self.assertFalse(plan["launchAuthorized"])
            self.assertEqual(plan["trust"], "CANDIDATE_UNVERIFIED")
            self.assertEqual(plan["testMatrix"], [])
            self.assertEqual(plan["resolved"]["sha"], sha)

    def test_cli_validate_and_bad_request_exit_code(self):
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "r.json"
            p.write_text(json.dumps(valid_request()), encoding="utf-8")
            self.assertEqual(main(["validate", "--request", str(p)]), 0)
            p.write_text(json.dumps({"schema": "nope"}), encoding="utf-8")
            self.assertEqual(main(["validate", "--request", str(p)]), 2)


if __name__ == "__main__":
    unittest.main()
