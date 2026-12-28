import argparse
import importlib.util
import io
import json
import tempfile
import unittest
from unittest import mock
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
REPORT = ROOT / "packages" / "visual" / "tests" / "skin_latency_report.py"
SPEC = importlib.util.spec_from_file_location("skin_latency_report", REPORT)
assert SPEC is not None and SPEC.loader is not None
report = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(report)
TREND_PATH = ROOT / "packages" / "visual" / "tests" / "skin_latency_trend.py"
TREND_SPEC = importlib.util.spec_from_file_location("skin_latency_trend", TREND_PATH)
assert TREND_SPEC is not None and TREND_SPEC.loader is not None
trend = importlib.util.module_from_spec(TREND_SPEC)
TREND_SPEC.loader.exec_module(trend)


def make_result(values, errors=None, warmups=5):
    return {
        "environment": "Chromium fixture (not native)",
        "browser": "fixture",
        "warmups": [{} for _ in range(warmups)],
        "measurements": [{"ms": value, "profile": "Cyber Grid" if index % 2 == 0 else "Terminal Classic"} for index, value in enumerate(values)],
        "target_ms": 200,
        "errors": list(errors or []),
    }


class SkinLatencyResultTests(unittest.TestCase):
    def test_p95_within_target_passes_with_30_measurements(self):
        result = report.finalize_result(make_result([150] * 30))
        self.assertEqual(result["status"], "PASS")
        self.assertEqual(result["p95_ms"], 150)
        self.assertEqual(result["over_100_ms"], 30)

    def test_p95_above_target_fails(self):
        result = report.finalize_result(make_result([50] * 28 + [250, 250]))
        self.assertEqual(result["status"], "FAIL")
        self.assertEqual(result["p95_ms"], 250)
        self.assertEqual(result["max_ms"], 250)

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
        self.assertIn("**Threshold:** p95 ≤ 200 ms", summary)
        self.assertIn("30 measured / 5 warmups", summary)
        self.assertIn("50.000 / 50.000 / 50.000", summary)
        self.assertIn("**Over 100 ms:** 0", summary)
        self.assertNotIn("⚠️", summary)

    def test_fail_summary_contains_alert_and_threshold_count(self):
        result = report.finalize_result(make_result([50] * 28 + [250, 250]))
        summary = report.format_job_summary(result)
        self.assertIn("**Status:** FAIL", summary)
        self.assertIn("⚠️ **Skin latency gate FAIL:**", summary)
        self.assertIn("**Over 100 ms:** 2", summary)
        self.assertIn("250.000", summary)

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


class SkinLatencyTrendTests(unittest.TestCase):
    def metadata(self):
        return {
            "schema": "drm.skin-latency-previous.v1",
            "status": "AVAILABLE",
            "runId": 123,
            "runUrl": "https://github.com/owner/repo/actions/runs/123",
            "artifactName": "desktop-browser-" + "a" * 40,
        }

    def test_fail_summary_has_alert_and_exact_evidence_link(self):
        result = report.finalize_result(make_result([250] * 30))
        result = trend.attach_context(result, {
            "GITHUB_SERVER_URL": "https://github.com",
            "GITHUB_REPOSITORY": "owner/repo",
            "GITHUB_RUN_ID": "999",
            "DRM_LATENCY_ARTIFACT_NAME": "desktop-browser-abc",
        })
        summary = report.format_job_summary(result)
        self.assertIn("⚠️ **Skin latency gate FAIL:**", summary)
        self.assertIn("[desktop-browser-abc/skin-latency.json](https://github.com/owner/repo/actions/runs/999#artifacts)", summary)
        self.assertIn("Trend vs previous run:** UNAVAILABLE", summary)

    def test_comparable_trend_has_signed_deltas_and_previous_link(self):
        previous = report.finalize_result(make_result([50] * 30))
        current = report.finalize_result(make_result([75] * 30))
        current["trend"] = trend.compare(current, previous, self.metadata())
        self.assertEqual(current["trend"]["status"], "COMPARABLE")
        self.assertEqual(current["trend"]["deltas"]["p95Ms"], 25)
        self.assertEqual(current["trend"]["deltas"]["over100Ms"], 0)
        summary = report.format_job_summary(current)
        self.assertIn("p95 +25.000 ms", summary)
        self.assertIn("[run 123](https://github.com/owner/repo/actions/runs/123)", summary)

    def test_non_comparable_trend_is_unavailable_not_zero(self):
        previous = report.finalize_result(make_result([50] * 30))
        current = report.finalize_result(make_result([75] * 30))
        previous["browser"] = "different-browser"
        previous["target_ms"] = 100
        comparison = trend.compare(current, previous, self.metadata())
        self.assertEqual(comparison["status"], "UNAVAILABLE")
        self.assertIsNone(comparison["deltas"])
        self.assertIn("browser differs", comparison["reason"])
        self.assertIn("target_ms differs", comparison["reason"])
        current["trend"] = comparison
        self.assertIn("UNAVAILABLE", report.format_job_summary(current))

    def test_invalid_previous_json_is_unavailable_without_raising(self):
        with tempfile.TemporaryDirectory() as directory:
            previous = Path(directory) / "previous.json"
            metadata = Path(directory) / "metadata.json"
            previous.write_text("not-json", encoding="utf-8")
            metadata.write_text(json.dumps(self.metadata()), encoding="utf-8")
            result = report.finalize_result(make_result([50] * 30))
            result = trend.attach_context(result, {
                "DRM_PREVIOUS_LATENCY_JSON": str(previous),
                "DRM_PREVIOUS_METADATA_JSON": str(metadata),
            })
        self.assertEqual(result["trend"]["status"], "UNAVAILABLE")
        self.assertIsNone(result["trend"]["deltas"])

    def test_zip_extraction_reads_exactly_one_latency_json(self):
        buffer = io.BytesIO()
        with ZipFile(buffer, "w") as bundle:
            bundle.writestr("skin-latency.json", json.dumps({"status": "PASS"}))
            bundle.writestr("screenshot.png", b"image")
        self.assertEqual(trend.extract_latency_json(buffer.getvalue()), {"status": "PASS"})
        duplicate = io.BytesIO()
        with ZipFile(duplicate, "w") as bundle:
            bundle.writestr("skin-latency.json", "{}")
            bundle.writestr("nested/skin-latency.json", "{}")
        with self.assertRaisesRegex(trend.TrendError, "exactly one"):
            trend.extract_latency_json(duplicate.getvalue())

    def test_previous_loader_selects_exact_artifact_and_excludes_current(self):
        buffer = io.BytesIO()
        with ZipFile(buffer, "w") as bundle:
            bundle.writestr("skin-latency.json", json.dumps(report.finalize_result(make_result([50] * 30))))
        sha = "a" * 40

        def fake_json(endpoint, runner):
            if endpoint.endswith("/actions/runs/999"):
                return {"id": 999, "created_at": "2026-12-28T12:00:00Z"}
            if "/actions/workflows/core-candidate.yml/runs" in endpoint:
                return {"workflow_runs": [
                    {"id": 999, "created_at": "2026-12-28T12:00:00Z", "conclusion": "success"},
                    {"id": 123, "created_at": "2026-12-28T11:00:00Z", "conclusion": "success", "head_sha": sha, "html_url": "https://github.com/owner/repo/actions/runs/123"},
                ]}
            if endpoint.endswith("/actions/runs/123/artifacts?per_page=100"):
                return {"total_count": 1, "artifacts": [{"id": 55, "name": "desktop-browser-" + sha, "expired": False, "size_in_bytes": len(buffer.getvalue())}]}
            raise AssertionError(endpoint)

        with tempfile.TemporaryDirectory() as directory:
            args = argparse.Namespace(
                repository="owner/repo", workflow_file="core-candidate.yml", branch="main",
                current_run_id="999", artifact_prefix="desktop-browser-",
                output=Path(directory) / "previous.json", metadata=Path(directory) / "metadata.json",
            )
            with mock.patch.object(trend, "_json_api", side_effect=fake_json), mock.patch.object(
                trend, "_bytes_api", return_value=buffer.getvalue()
            ):
                metadata = trend.previous_artifact(args)
            self.assertEqual(metadata["status"], "AVAILABLE")
            self.assertEqual(metadata["runId"], 123)
            self.assertEqual(metadata["artifactId"], 55)
            self.assertEqual(metadata["searchedRunIds"], [123])
            self.assertEqual(json.loads(args.output.read_text(encoding="utf-8"))["status"], "PASS")


class SkinLatencyWorkflowTests(unittest.TestCase):
    def test_browser_workflows_run_gate_and_upload_json(self):
        for relative, workflow_file in (
            (".github/workflows/core-candidate.yml", "core-candidate.yml"),
            (".github/workflows/visual-browser.yml", "visual-browser.yml"),
        ):
            with self.subTest(workflow=relative):
                text = (ROOT / relative).read_text(encoding="utf-8")
                self.assertEqual(text.count("packages/visual/tests/skin-latency.py"), 1)
                self.assertIn("skin-latency.json", text)
                self.assertIn("command -v google-chrome", text)
                self.assertIn("actions: read", text)
                self.assertIn("skin_latency_trend.py", text)
                self.assertIn("previous --repository", text)
                self.assertIn("git show \"$DRM_BASE_SHA:packages/visual/tests/skin_latency_trend.py\"", text)
                self.assertIn("source=candidate-bootstrap", text)
                self.assertIn(f"--workflow-file {workflow_file}", text)
                self.assertIn("DRM_LATENCY_ARTIFACT_NAME: desktop-browser-${{ github.sha }}", text)
                self.assertIn("DRM_PREVIOUS_LATENCY_JSON", text)
                self.assertIn("DRM_PREVIOUS_METADATA_JSON", text)

    def test_browser_script_writes_summary_and_engineering_runs_tests(self):
        script = (ROOT / "packages" / "visual" / "tests" / "skin-latency.py").read_text(encoding="utf-8")
        self.assertIn("result = finalize_result(result)", script)
        self.assertIn("result = attach_context(result, os.environ)", script)
        self.assertIn('os.environ.get("GITHUB_STEP_SUMMARY")', script)
        self.assertIn("write_job_summary(result, summary_path)", script)
        core = (ROOT / ".github" / "workflows" / "core-candidate.yml").read_text(encoding="utf-8")
        self.assertIn("test_skin_latency_gate", core)


if __name__ == "__main__":
    unittest.main()
