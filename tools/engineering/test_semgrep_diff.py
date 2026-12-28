from __future__ import annotations

import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

from tools.engineering import semgrep_diff


BASE = "1" * 40
HEAD = "2" * 40


def payload(severity: str = "ERROR") -> dict:
    return {
        "results": [
            {
                "check_id": "drm-python-dangerous-eval",
                "path": "fixture.py",
                "start": {"line": 3},
                "end": {"line": 3},
                "extra": {"severity": severity, "message": "Avoid eval | use parser\nnext"},
            }
        ],
        "errors": [],
    }


class SemgrepDiffTests(unittest.TestCase):
    def test_error_finding_fails_and_writes_summary_and_json(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            output = root / "report.json"
            summary = root / "summary.md"
            completed = subprocess.CompletedProcess([], 0, json.dumps(payload("ERROR")), "")
            with mock.patch.object(semgrep_diff, "changed_files", return_value=["fixture.py"]), mock.patch.object(
                semgrep_diff.subprocess, "run", return_value=completed
            ):
                result = semgrep_diff.main(
                    ["--repo", str(root), "--base", BASE, "--head", HEAD, "--scanner", "semgrep", "--output", str(output), "--summary", str(summary)]
                )
            self.assertEqual(result, 1)
            report = json.loads(output.read_text(encoding="utf-8"))
            self.assertEqual(report["status"], "FAIL")
            self.assertEqual(report["highSeverityCount"], 1)
            text = summary.read_text(encoding="utf-8")
            self.assertIn("drm-python-dangerous-eval", text)
            self.assertIn("fixture.py:3", text)
            self.assertIn("Avoid eval \\| use parser next", text)

    def test_warning_is_reported_without_failing(self):
        report = semgrep_diff.normalize(payload("WARNING"), ["fixture.py"], 0)
        self.assertEqual(report["status"], "PASS")
        self.assertEqual(report["highSeverityCount"], 0)
        self.assertIn("WARNING", semgrep_diff.render_summary(report))

    def test_scan_errors_fail_closed(self):
        report = semgrep_diff.normalize(payload("WARNING"), ["fixture.py"], 2)
        self.assertEqual(report["status"], "ERROR")
        self.assertIn("status 2", report["errors"][-1])

    def test_no_changed_files_skips_scanner(self):
        with tempfile.TemporaryDirectory() as directory:
            with mock.patch.object(semgrep_diff, "changed_files", return_value=[]), mock.patch.object(
                semgrep_diff.subprocess, "run"
            ) as run:
                result = semgrep_diff.main(["--repo", directory, "--base", BASE, "--head", HEAD])
            self.assertEqual(result, 0)
            run.assert_not_called()

    def test_changed_files_are_sorted_and_missing_files_are_excluded(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "keep.py").write_text("pass\n", encoding="utf-8")
            completed = subprocess.CompletedProcess([], 0, "z.py\0keep.py\0deleted.py\0", "")
            with mock.patch.object(semgrep_diff.subprocess, "run", return_value=completed):
                files = semgrep_diff.changed_files(root, BASE, HEAD)
            self.assertEqual(files, ["keep.py"])

    def test_inexact_revision_is_rejected(self):
        with self.assertRaisesRegex(semgrep_diff.ScanError, "40-hex"):
            semgrep_diff.changed_files(Path.cwd(), "main", HEAD)

    def test_workflow_has_separate_fast_job_and_pinned_scanner(self):
        root = Path(__file__).resolve().parents[2]
        workflow = (root / ".github/workflows/core-candidate.yml").read_text(encoding="utf-8")
        job = workflow.split("  semgrep:\n", 1)[1].split("  core:\n", 1)[0]
        self.assertIn("timeout-minutes: 5", job)
        self.assertIn("actions/setup-python@ece7cb06caefa5fff74198d8649806c4678c61a1", job)
        self.assertIn("python-version: '3.12'", job)
        self.assertIn("semgrep==1.90.0", job)
        self.assertIn('"$RUNNER_TEMP/semgrep-trusted/constraints.txt"', job)
        self.assertIn("git show \"$DRM_BASE_SHA:tools/engineering/semgrep_diff.py\"", job)
        self.assertIn("git show \"$DRM_BASE_SHA:.github/semgrep/rules.yml\"", job)
        self.assertIn("source=candidate-bootstrap", job)
        self.assertIn("semgrep_diff.py", job)
        self.assertIn("$GITHUB_STEP_SUMMARY", job)
        self.assertIn("if: always()", job)
        rules = (root / ".github/semgrep/rules.yml").read_text(encoding="utf-8")
        self.assertIn("severity: ERROR", rules)
        self.assertIn("drm-python-dangerous-eval", rules)


if __name__ == "__main__":
    unittest.main()
