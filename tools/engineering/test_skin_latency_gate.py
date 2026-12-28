import importlib.util
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPORT = ROOT / "packages" / "visual" / "tests" / "skin_latency_report.py"
SPEC = importlib.util.spec_from_file_location("skin_latency_report", REPORT)
assert SPEC is not None and SPEC.loader is not None
report = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(report)


def make_result(values, errors=None, warmups=5):
    return {
        "environment": "Chromium fixture (not native)",
        "browser": "fixture",
        "warmups": [{} for _ in range(warmups)],
        "measurements": [{"ms": value} for value in values],
        "target_ms": 100,
        "errors": list(errors or []),
    }


class SkinLatencyResultTests(unittest.TestCase):
    def test_exactly_100_ms_passes_with_30_measurements(self):
        result = report.finalize_result(make_result([100] * 30))
        self.assertEqual(result["status"], "PASS")
        self.assertEqual(result["over_100_ms"], 0)
        self.assertEqual(result["max_ms"], 100)

    def test_above_100_ms_fails_and_reports_count(self):
        result = report.finalize_result(make_result([50] * 29 + [100.001]))
        self.assertEqual(result["status"], "FAIL")
        self.assertEqual(result["over_100_ms"], 1)
        self.assertEqual(result["max_ms"], 100.001)

    def test_missing_samples_and_browser_errors_fail_closed(self):
        for result in (
            make_result([50] * 29),
            make_result([50] * 30, errors=["browser failed"]),
            make_result([], warmups=0),
        ):
            with self.subTest(result=result):
                self.assertEqual(report.finalize_result(result)["status"], "FAIL")

    def test_empty_measurements_are_unavailable_not_zero(self):
        result = report.finalize_result(make_result([]))
        self.assertIsNone(result["median_ms"])
        self.assertIsNone(result["p95_ms"])
        self.assertIsNone(result["max_ms"])


class SkinLatencySummaryTests(unittest.TestCase):
    def test_pass_summary_contains_actual_metrics_without_alert(self):
        result = report.finalize_result(make_result([50] * 30))
        summary = report.format_job_summary(result)
        self.assertIn("**Status:** PASS", summary)
        self.assertIn("**Threshold:** every measured application ≤ 100 ms", summary)
        self.assertIn("30 measured / 5 warmups", summary)
        self.assertIn("50.000 / 50.000 / 50.000", summary)
        self.assertIn("**Over 100 ms:** 0", summary)
        self.assertNotIn("⚠️", summary)

    def test_fail_summary_contains_alert_and_threshold_count(self):
        result = report.finalize_result(make_result([50] * 29 + [101]))
        summary = report.format_job_summary(result)
        self.assertIn("**Status:** FAIL", summary)
        self.assertIn("⚠️ **Skin latency gate FAIL:**", summary)
        self.assertIn("**Over 100 ms:** 1", summary)
        self.assertIn("101.000", summary)

    def test_error_summary_marks_unavailable_metrics(self):
        result = report.finalize_result(make_result([], errors=["browser failed"], warmups=0))
        summary = report.format_job_summary(result)
        self.assertIn("UNAVAILABLE / UNAVAILABLE / UNAVAILABLE", summary)
        self.assertIn("**Errors:** 1", summary)
        self.assertIn("⚠️", summary)

    def test_job_summary_is_appended_as_utf8(self):
        result = report.finalize_result(make_result([50] * 30))
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "summary.md"
            path.write_text("existing\n", encoding="utf-8")
            report.write_job_summary(result, path)
            summary = path.read_text(encoding="utf-8")
        self.assertTrue(summary.startswith("existing\n### Skin latency gate"))
        self.assertIn("Chromium fixture", summary)


class SkinLatencyWorkflowTests(unittest.TestCase):
    def test_browser_workflows_run_gate_and_upload_json(self):
        for relative in (
            ".github/workflows/core-candidate.yml",
            ".github/workflows/visual-browser.yml",
        ):
            with self.subTest(workflow=relative):
                text = (ROOT / relative).read_text(encoding="utf-8")
                self.assertEqual(text.count("packages/visual/tests/skin-latency.py"), 1)
                self.assertIn("skin-latency.json", text)
                self.assertIn("command -v google-chrome", text)

    def test_browser_script_writes_summary_and_engineering_runs_tests(self):
        script = (ROOT / "packages" / "visual" / "tests" / "skin-latency.py").read_text(encoding="utf-8")
        self.assertIn("result = finalize_result(result)", script)
        self.assertIn('os.environ.get("GITHUB_STEP_SUMMARY")', script)
        self.assertIn("write_job_summary(result, summary_path)", script)
        core = (ROOT / ".github" / "workflows" / "core-candidate.yml").read_text(encoding="utf-8")
        self.assertIn("test_skin_latency_gate", core)


if __name__ == "__main__":
    unittest.main()
