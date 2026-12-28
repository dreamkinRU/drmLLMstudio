from __future__ import annotations

from datetime import datetime, timedelta, timezone
import json
from pathlib import Path
import unittest
from unittest import mock

from scripts import flake_watch


NOW = datetime(2026, 12, 28, 12, tzinfo=timezone.utc)


def run(run_id=1, attempt=3):
    return {
        "id": run_id,
        "name": "Fast",
        "run_attempt": attempt,
        "status": "completed",
        "conclusion": "success",
        "head_branch": "feature",
        "head_sha": "a" * 40,
        "html_url": f"https://github.com/owner/repo/actions/runs/{run_id}",
        "created_at": "2026-12-28T11:00:00Z",
    }


def attempt(number, run_id=1):
    return {"id": run_id, "run_attempt": number, "status": "completed", "conclusion": "success"}


def job(job_id, name="browser", conclusion="success"):
    return {
        "id": job_id,
        "name": name,
        "status": "completed",
        "conclusion": conclusion,
        "html_url": f"https://github.com/owner/repo/actions/runs/1/job/{job_id}",
        "started_at": f"2026-12-28T11:{job_id % 60:02d}:00Z",
        "completed_at": f"2026-12-28T11:{job_id % 60:02d}:30Z",
    }


class FlakeWatchAnalysisTests(unittest.TestCase):
    def test_attempt_transitions_distinguish_failure_recovery_and_copied_jobs(self):
        attempts = [
            (attempt(1), [job(1), job(10, "stable")]),
            (attempt(2), [job(2, conclusion="failure"), job(10, "stable")]),
            (attempt(3), [job(3), job(10, "stable")]),
        ]
        result = flake_watch.analyze_run("owner/repo", run(), attempts)
        self.assertEqual(len(result["transitions"]), 2)
        first, second = result["transitions"]
        self.assertTrue(first["rerunAfterSuccess"])
        self.assertTrue(first["failureAfterSuccess"])
        self.assertFalse(first["successAfterFailure"])
        self.assertTrue(second["successAfterFailure"])
        self.assertFalse(second["rerunAfterSuccess"])
        self.assertEqual(len(result["findings"]), 2)
        self.assertFalse(any(item["jobName"] == "stable" for item in result["transitions"]))

    def test_skipped_and_in_progress_jobs_are_not_executions(self):
        attempts = [
            (attempt(1), [job(1)]),
            (attempt(2), [job(2, conclusion="skipped")]),
            (attempt(3), [job(3, conclusion=None)]),
        ]
        result = flake_watch.analyze_run("owner/repo", run(), attempts)
        self.assertEqual(result["transitions"], [])

    def test_new_id_with_identical_timestamps_is_a_copied_job(self):
        original = job(1)
        copied = job(2)
        copied["started_at"] = original["started_at"]
        copied["completed_at"] = original["completed_at"]
        result = flake_watch.analyze_run(
            "owner/repo",
            run(attempt=2),
            [(attempt(1), [original]), (attempt(2), [copied])],
        )
        self.assertEqual(result["transitions"], [])

    def test_duplicate_job_name_fails_closed_for_that_name(self):
        attempts = [
            (attempt(1), [job(1)]),
            (attempt(2), [job(2), job(3, conclusion="failure")]),
        ]
        result = flake_watch.analyze_run("owner/repo", run(attempt=2), attempts)
        self.assertEqual(result["transitions"], [])
        self.assertIn("Ambiguous duplicate job name", result["warnings"][0])

    def test_report_counts_and_markdown_links(self):
        analysis = flake_watch.analyze_run(
            "owner/repo",
            run(attempt=2),
            [(attempt(1), [job(1)]), (attempt(2), [job(2, conclusion="failure")])],
        )
        report = flake_watch.build_report("owner/repo", [run(attempt=2)], 1, [analysis], NOW - timedelta(days=7), NOW)
        self.assertEqual(report["coverage"]["rerunCandidateRuns"], 1)
        self.assertEqual(report["counts"]["failureAfterSuccess"], 1)
        markdown = flake_watch.render_markdown(report)
        self.assertIn("[Fast #1](https://github.com/owner/repo/actions/runs/1)", markdown)
        self.assertIn("failureAfterSuccess", markdown)
        self.assertIn("not automatic proof", markdown)


class FlakeWatchApiTests(unittest.TestCase):
    def test_run_listing_paginates_complete_window(self):
        first = run(1, 1)
        second = run(2, 2)
        third = run(3, 1)
        pages = [
            {"total_count": 3, "workflow_runs": [first, second]},
            {"total_count": 3, "workflow_runs": [third]},
        ]
        with mock.patch.object(flake_watch, "_api", side_effect=pages) as api:
            runs, total = flake_watch.fetch_runs("owner/repo", NOW - timedelta(days=7), 2000)
        self.assertEqual(total, 3)
        self.assertEqual([item["id"] for item in runs], [1, 2, 3])
        self.assertEqual(api.call_count, 2)
        self.assertIn("created=", api.call_args_list[0].args[0])

    def test_empty_early_page_and_out_of_window_run_fail(self):
        with mock.patch.object(flake_watch, "_api", side_effect=[
            {"total_count": 2, "workflow_runs": [run(1, 1)]},
            {"total_count": 2, "workflow_runs": []},
        ]):
            with self.assertRaisesRegex(flake_watch.FlakeWatchError, "ended before"):
                flake_watch.fetch_runs("owner/repo", NOW - timedelta(days=7), 2000)
        outside = run(1, 1)
        outside["created_at"] = "2026-12-01T00:00:00Z"
        with mock.patch.object(flake_watch, "_api", return_value={"total_count": 1, "workflow_runs": [outside]}):
            with self.assertRaisesRegex(flake_watch.FlakeWatchError, "outside"):
                flake_watch.fetch_runs("owner/repo", NOW - timedelta(days=7), 2000)

    def test_run_safety_cap_fails_before_excess_download(self):
        with mock.patch.object(flake_watch, "_api", return_value={"total_count": 2001, "workflow_runs": []}):
            with self.assertRaisesRegex(flake_watch.FlakeWatchError, "safety cap"):
                flake_watch.fetch_runs("owner/repo", NOW - timedelta(days=7), 2000)

    def test_generate_fetches_attempts_only_for_rerun_candidates(self):
        runs = [run(1, 1), run(2, 2)]
        with mock.patch.object(flake_watch, "fetch_runs", side_effect=[(runs, 2)] + [([], 0)] * 6) as fetch_runs, mock.patch.object(
            flake_watch, "fetch_attempt", side_effect=lambda repository, run_id, number, runner=None: attempt(number, run_id)
        ) as fetch_attempt, mock.patch.object(
            flake_watch, "fetch_jobs", return_value=[job(1)]
        ) as fetch_jobs:
            report = flake_watch.generate("owner/repo", NOW, 7, 2000, 100, 20)
        self.assertEqual(report["coverage"]["inspectedRerunRuns"], 1)
        self.assertEqual(fetch_runs.call_count, 7)
        self.assertEqual(fetch_attempt.call_count, 2)
        self.assertEqual(fetch_jobs.call_count, 2)
        self.assertEqual(fetch_attempt.call_args_list[0].args[1], 2)

    def test_adjacent_slices_deduplicate_boundary_run(self):
        with mock.patch.object(flake_watch, "fetch_runs", side_effect=[([run(1, 1)], 1), ([run(1, 1)], 1)] + [([], 0)] * 5):
            report = flake_watch.generate("owner/repo", NOW, 7, 2000, 100, 20)
        self.assertEqual(report["coverage"]["scannedRuns"], 1)
        self.assertEqual(report["coverage"]["reportedTotalRuns"], 1)

    def test_workflow_is_read_only_and_scheduled(self):
        workflow = (Path(__file__).resolve().parents[2] / ".github/workflows/flake-watch.yml").read_text(encoding="utf-8")
        self.assertIn("schedule:", workflow)
        self.assertIn("workflow_dispatch:", workflow)
        self.assertIn("pull_request:", workflow)
        self.assertIn("paths:", workflow)
        self.assertNotIn("pull_request_target", workflow)
        self.assertIn("actions: read", workflow)
        self.assertNotIn("contents: write", workflow)
        self.assertIn("scripts/flake_watch.py", workflow)
        self.assertIn("$GITHUB_STEP_SUMMARY", workflow)


if __name__ == "__main__":
    unittest.main()
