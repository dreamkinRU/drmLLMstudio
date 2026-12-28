from __future__ import annotations

from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

from tools.engineering import cache_report


NOW = datetime(2026, 12, 31, tzinfo=timezone.utc)
HASH_A = "a" * 64
HASH_B = "b" * 64


def cache(
    cache_id: int,
    key: str,
    age_days: int,
    ref: str = "refs/heads/feature",
    size: int = 1024 * 1024,
) -> dict:
    created = f"2026-12-{31 - age_days:02d}T00:00:00Z" if age_days <= 30 else "2026-11-01T00:00:00Z"
    accessed = f"2026-12-{31 - age_days:02d}T00:00:00Z" if age_days <= 30 else "2026-11-01T00:00:00Z"
    return {
        "id": cache_id,
        "key": key,
        "version": "version-1",
        "size_in_bytes": size,
        "created_at": created,
        "last_accessed_at": accessed,
        "ref": ref,
    }


class CacheReportTests(unittest.TestCase):
    def test_sizes_age_duplicates_and_primary_protection(self):
        prefix = "drm-shared-v1-windows-x64-npm-"
        caches = [
            cache(1, prefix + HASH_A, 20, size=2 * 1024 * 1024),
            cache(2, prefix + HASH_B, 20, size=3 * 1024 * 1024),
            cache(3, prefix + "c" * 64, 2, size=4 * 1024 * 1024),
            cache(4, "old-main", 30, ref="refs/heads/main", size=5 * 1024 * 1024),
        ]
        report = cache_report.build_report(
            "owner/repo", caches, NOW, primary_keys={prefix + HASH_A}
        )
        self.assertEqual(report["totalCount"], 4)
        self.assertEqual(report["totalBytes"], 14 * 1024 * 1024)
        self.assertEqual(report["duplicateGroupCount"], 1)
        by_id = {item["id"]: item for item in report["caches"]}
        self.assertTrue(by_id[1]["primary"])
        self.assertFalse(by_id[1]["pruneCandidate"])
        self.assertTrue(by_id[2]["pruneCandidate"])
        self.assertFalse(by_id[3]["pruneCandidate"])
        self.assertTrue(by_id[4]["primary"])
        self.assertFalse(by_id[4]["pruneCandidate"])
        self.assertEqual(report["pruneCandidateCount"], 1)
        self.assertEqual(by_id[1]["restoreGroup"], prefix)
        self.assertTrue(report["prune"]["dryRun"])
        summary = cache_report.render_summary(report)
        self.assertIn("Duplicate restore groups", summary)
        self.assertIn(prefix + HASH_B, summary)

    def test_explicit_longest_restore_prefix_wins(self):
        key = "drm-desktop-v3-image-dependency-source"
        group = cache_report.restore_group(key, ["drm-", "drm-desktop-v3-"])
        self.assertEqual(group, "drm-desktop-v3-")

    def test_last_accessed_falls_back_to_created(self):
        item = cache(1, "key", 10)
        item["last_accessed_at"] = None
        report = cache_report.build_report("owner/repo", [item], NOW)
        self.assertEqual(report["caches"][0]["ageDays"], 10.0)

    def test_fetch_uses_gh_api_pagination(self):
        pages = [
            subprocess.CompletedProcess([], 0, json.dumps({"total_count": 3, "actions_caches": [{"id": 1}, {"id": 2}]}), ""),
            subprocess.CompletedProcess([], 0, json.dumps({"total_count": 3, "actions_caches": [{"id": 3}]}), ""),
        ]
        with mock.patch.object(cache_report.subprocess, "run", side_effect=pages) as run:
            caches = cache_report.fetch_caches("owner/repo")
        self.assertEqual([item["id"] for item in caches], [1, 2, 3])
        self.assertEqual(run.call_count, 2)
        self.assertIn("page=1", run.call_args_list[0].args[0][2])
        self.assertIn("page=2", run.call_args_list[1].args[0][2])

    def test_prune_deletes_only_old_non_primary_candidates(self):
        prefix = "npm-"
        caches = [
            cache(1, prefix + HASH_A, 20),
            cache(2, prefix + HASH_B, 20),
            cache(3, "main-old", 20, ref="refs/heads/main"),
        ]
        report = cache_report.build_report("owner/repo", caches, NOW, primary_keys={prefix + HASH_A})
        completed = subprocess.CompletedProcess([], 0, "{}", "")
        with mock.patch.object(cache_report.subprocess, "run", return_value=completed) as run:
            cache_report.prune(report)
        self.assertEqual(report["prune"]["deletedIds"], [2])
        self.assertEqual(run.call_count, 1)
        command = run.call_args.args[0]
        self.assertEqual(command[:4], ["gh", "api", "-X", "DELETE"])
        self.assertTrue(command[-1].endswith("/2"))

    def test_prune_failure_is_error(self):
        report = cache_report.build_report("owner/repo", [cache(2, "old-" + HASH_A, 20)], NOW)
        failed = subprocess.CompletedProcess([], 1, "", "denied")
        with mock.patch.object(cache_report.subprocess, "run", return_value=failed):
            cache_report.prune(report)
        self.assertEqual(report["status"], "ERROR")
        self.assertEqual(report["prune"]["deletedIds"], [])
        self.assertIn("denied", report["prune"]["errors"][0])

    def test_cli_defaults_to_report_without_prune(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "report.json"
            with mock.patch.object(cache_report, "fetch_caches", return_value=[]), mock.patch.object(
                cache_report, "prune"
            ) as prune:
                result = cache_report.main(
                    ["--repository", "owner/repo", "--now", "2026-12-31T00:00:00Z", "--output", str(output)]
                )
            self.assertEqual(result, 0)
            prune.assert_not_called()
            self.assertTrue(json.loads(output.read_text(encoding="utf-8"))["prune"]["dryRun"])

    def test_invalid_api_response_fails(self):
        failed = subprocess.CompletedProcess([], 1, "", "API unavailable")
        with mock.patch.object(cache_report.subprocess, "run", return_value=failed):
            with self.assertRaisesRegex(cache_report.CacheReportError, "API unavailable"):
                cache_report.fetch_caches("owner/repo")

    def test_scope_workflow_report_is_read_only(self):
        root = Path(__file__).resolve().parents[2]
        workflow = (root / ".github/workflows/scope-candidate.yml").read_text(encoding="utf-8")
        job = workflow.split("  cache_hygiene:\n", 1)[1]
        self.assertIn("actions: read", job)
        self.assertIn("cache_report.py", job)
        self.assertIn("git show \"$DRM_BASE_SHA:tools/engineering/cache_report.py\"", job)
        self.assertIn("source=candidate-bootstrap", job)
        self.assertIn("$GITHUB_STEP_SUMMARY", job)
        self.assertNotRegex(job, r"cache_report\.py[^\n]*--prune")


if __name__ == "__main__":
    unittest.main()
