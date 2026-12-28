from __future__ import annotations

from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess
import unittest
from unittest import mock

from scripts import release_diff


BASE = "1" * 40
MIDDLE = "2" * 40
HEAD = "3" * 40
NOW = datetime(2026, 12, 31, tzinfo=timezone.utc)


def payload() -> dict:
    return {
        "status": "ahead",
        "ahead_by": 3,
        "behind_by": 0,
        "total_commits": 3,
        "base_commit": {"sha": BASE},
        "html_url": "https://github.com/owner/repo/compare/v0.1.0...v0.1.1",
        "commits": [
            {"sha": BASE, "commit": {"message": "feat: direct commit\n\nRefs #99"}},
            {"sha": MIDDLE, "commit": {"message": "Merge pull request #42 from owner/feature\n\nfeat: merged"}},
            {"sha": HEAD, "commit": {"message": "fix: squash (#43)"}},
        ],
        "files": [
            {
                "filename": "apps/desktop/src-tauri/tauri.conf.json",
                "status": "modified",
                "additions": 1,
                "deletions": 1,
                "changes": 2,
                "patch": '@@ -1 +1 @@\n-  "version": "0.1.0",\n+  "version": "0.1.1",',
            },
            {
                "filename": "docs/releases/v0.1.1.md",
                "status": "added",
                "additions": 10,
                "deletions": 0,
                "changes": 10,
            },
            {
                "filename": "src/app.ts",
                "status": "modified",
                "additions": 4,
                "deletions": 2,
                "changes": 6,
            },
        ],
    }


class ReleaseDiffTests(unittest.TestCase):
    def test_compare_report_contains_prs_files_and_versions(self):
        report = release_diff.build_report("owner/repo", "v0.1.0", "v0.1.1", BASE, HEAD, payload(), NOW)
        self.assertEqual(report["schema"], "drm.release-diff.v1")
        self.assertEqual([item["number"] for item in report["pullRequests"]], [42, 43])
        self.assertEqual(len(report["unassociatedCommits"]), 1)
        self.assertEqual(report["unassociatedCommits"][0]["pullRequests"], [])
        self.assertEqual(report["versionChanges"], [{"file": "apps/desktop/src-tauri/tauri.conf.json", "from": "0.1.0", "to": "0.1.1"}])
        self.assertEqual(report["releaseNotes"], ["docs/releases/v0.1.1.md"])
        self.assertEqual(report["totals"], {"files": 3, "additions": 15, "deletions": 3, "changes": 18})
        markdown = release_diff.render_markdown(report)
        self.assertIn("[#42](https://github.com/owner/repo/pull/42)", markdown)
        self.assertIn("`src/app.ts`", markdown)
        self.assertIn(BASE, markdown)
        self.assertIn(HEAD, markdown)

    def test_toml_version_patch_is_supported(self):
        data = payload()
        data["files"][0]["filename"] = "apps/desktop/src-tauri/Cargo.toml"
        data["files"][0]["patch"] = '@@ -1 +1 @@\n-version = "0.1.0"\n+version = "0.1.1"'
        report = release_diff.build_report("owner/repo", "v0.1.0", "v0.1.1", BASE, HEAD, data, NOW)
        self.assertEqual(report["versionChanges"][0]["to"], "0.1.1")

    def test_truncated_compare_fails_closed(self):
        data = payload()
        data["total_commits"] = 4
        with self.assertRaisesRegex(release_diff.ReleaseDiffError, "truncated"):
            release_diff.build_report("owner/repo", "v0.1.0", "v0.1.1", BASE, HEAD, data, NOW)
        data = payload()
        data["files"] = [dict(data["files"][2]) for _ in range(300)]
        with self.assertRaisesRegex(release_diff.ReleaseDiffError, "300-file"):
            release_diff.build_report("owner/repo", "v0.1.0", "v0.1.1", BASE, HEAD, data, NOW)

    def test_head_mismatch_fails(self):
        with self.assertRaisesRegex(release_diff.ReleaseDiffError, "head commit"):
            release_diff.build_report("owner/repo", "v0.1.0", "v0.1.1", BASE, MIDDLE, payload(), NOW)

    def test_only_explicit_pr_references_are_extracted(self):
        self.assertEqual(release_diff.pull_requests("feat: direct\n\nRefs #99"), [])
        self.assertEqual(release_diff.pull_requests("feat: squash (#12)"), [12])
        self.assertEqual(release_diff.pull_requests("Merge pull request #13 from owner/feature"), [13])

    def test_generate_resolves_both_tags_and_compare(self):
        def fake_api(repository, endpoint, runner):
            if endpoint == "git/ref/tags/v0.1.0":
                return {"object": {"sha": BASE, "type": "commit"}}
            if endpoint == "git/ref/tags/v0.1.1":
                return {"object": {"sha": HEAD, "type": "commit"}}
            if endpoint == "compare/v0.1.0...v0.1.1":
                return payload()
            raise AssertionError(endpoint)

        with mock.patch.object(release_diff, "_api", side_effect=fake_api) as api:
            report = release_diff.generate("owner/repo", "v0.1.0", "v0.1.1", NOW)
        self.assertEqual(report["head"]["sha"], HEAD)
        self.assertEqual(api.call_count, 3)

    def test_gh_api_uses_authenticated_cli(self):
        completed = subprocess.CompletedProcess([], 0, '{"object": {"sha": "' + BASE + '", "type": "commit"}}', "")
        with mock.patch.object(release_diff.subprocess, "run", return_value=completed) as run:
            sha = release_diff.resolve_tag("owner/repo", "v0.1.0")
        self.assertEqual(sha, BASE)
        self.assertEqual(run.call_args.args[0], ["gh", "api", "repos/owner/repo/git/ref/tags/v0.1.0"])

    def test_invalid_tag_is_rejected(self):
        with self.assertRaisesRegex(release_diff.ReleaseDiffError, "Invalid release tag"):
            release_diff.resolve_tag("owner/repo", "main;whoami")


if __name__ == "__main__":
    unittest.main()
