from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("rc_release", ROOT / "tools" / "engineering" / "rc_release.py")
assert SPEC and SPEC.loader
rc = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(rc)

REPO = "dreamkinRU/drmLLMstudio"
OWNER = "dreamkinRU"
SOURCE = "a" * 40
DISPATCH = "b" * 40
TREE = "c" * 40
RECIPE = "d" * 40
ENVIRONMENT = "e" * 40
DIGEST = "sha256:" + "1" * 64


def write_json(path: Path, value: object) -> None:
    path.write_text(json.dumps(value), encoding="utf-8")


def proof(source: str, gates: list[str]) -> dict[str, object]:
    return {
        "status": "PASS",
        "source_sha": source,
        "gates": gates,
        "run": {"id": 10, "attempt": 1, "workflow": "production"},
        "jobs": [],
        "artifacts": [],
    }


def sums(root: Path, names: list[str]) -> None:
    lines = []
    for name in names:
        digest = hashlib.sha256((root / name).read_bytes()).hexdigest()
        lines.append(f"{digest}  {name}\n")
    (root / "SHA256SUMS.txt").write_text("".join(lines), encoding="ascii")


def manifest_args(root: Path, proofs: list[Path], version: str = "0.2.0") -> argparse.Namespace:
    return argparse.Namespace(
        root=root,
        project="drmLLMstudio",
        cycle_id="cycle-1",
        source_sha=SOURCE,
        tree_sha=TREE,
        version=version,
        recipe=".github/workflows/desktop-candidate.yml",
        recipe_sha=RECIPE,
        environment_recipe=".github/ci/environment.json",
        environment_recipe_sha=ENVIRONMENT,
        proof=[str(path) for path in proofs],
    )


def plan_args(candidate: Path, baseline: Path, before: Path, after: Path, output: Path, manifest_sha: str, baseline_sha: str, baseline_version: str = "0.1.0") -> argparse.Namespace:
    return argparse.Namespace(
        candidate_root=candidate,
        project="drmLLMstudio",
        cycle_id="cycle-1",
        source_sha=SOURCE,
        version="0.2.0",
        manifest_sha256=manifest_sha,
        baseline_root=baseline,
        baseline_before=before,
        baseline_after=after,
        baseline_id=99,
        baseline_tag=f"v{baseline_version}",
        baseline_version=baseline_version,
        baseline_manifest="SHA256SUMS.txt",
        baseline_manifest_sha256=baseline_sha,
        output=output,
    )


class RouteAndProvenanceTests(unittest.TestCase):
    def test_changed_scope_and_owner_command(self):
        self.assertEqual(rc.classify_paths(["docs/DEV_RC_STABLE.md"])["route"], "docs")
        self.assertEqual(rc.classify_paths([".github/workflows/rc-candidate.yml", "tools/engineering/rc_release.py"])["route"], "ci")
        self.assertEqual(rc.classify_paths(["crates/drm-llm/src/lib.rs"])["route"], "product")
        self.assertEqual(rc.classify_paths(["docs/DEV_RC_STABLE.md", "crates/drm-llm/src/lib.rs"])["route"], "mixed")
        rc.authorize(OWNER, OWNER, "refs/heads/develop", rc.RELEASE_COMMAND, "rc")
        rc.authorize(OWNER, OWNER, "refs/heads/develop", rc.RELEASE_COMMAND, "stable")
        with self.assertRaises(rc.ReleaseError):
            rc.authorize(OWNER, OWNER, "refs/heads/feature/dev-rc", rc.RELEASE_COMMAND, "rc")
        with self.assertRaises(rc.ReleaseError):
            rc.authorize(OWNER, OWNER, "refs/heads/main", rc.RELEASE_COMMAND, "stable")
        with self.assertRaises(rc.ReleaseError):
            rc.authorize("other", OWNER, "refs/heads/develop", rc.RELEASE_COMMAND, "rc")
        with self.assertRaises(rc.ReleaseError):
            rc.authorize(OWNER, OWNER, "refs/heads/develop", "ready", "rc")

    def test_exact_manual_run_artifact_and_fail_closed_checks(self):
        run = {
            "id": 11,
            "run_attempt": 1,
            "html_url": "https://example.invalid/run/11",
            "status": "completed",
            "conclusion": "success",
            "event": "workflow_dispatch",
            "head_sha": SOURCE,
            "path": ".github/workflows/core-candidate.yml@main",
            "head_repository": {"full_name": REPO},
            "actor": {"login": OWNER},
            "triggering_actor": {"login": OWNER},
            "head_branch": "develop",
        }
        jobs = [{
            "id": 21,
            "name": "core",
            "conclusion": "success",
            "labels": ["windows-2025-vs2026"],
            "runner_name": "runner-1",
            "steps": [{"name": "Workspace tests", "conclusion": "success", "number": 4}],
        }]
        artifacts = [{
            "id": 31,
            "name": "drmLLMstudio-Portable",
            "expired": False,
            "size_in_bytes": 10,
            "digest": DIGEST,
            "workflow_run": {"id": 11, "head_sha": SOURCE},
        }]

        def evaluate(expected: list[str] | None = None):
            return rc.evaluate_run(run, jobs, artifacts, ".github/workflows/core-candidate.yml", SOURCE, OWNER, REPO, "core", ["Workspace tests"], ["fast", "native"], [(31, "drmLLMstudio-Portable")], expected or [])

        self.assertEqual(evaluate([DIGEST])["status"], "PASS")
        for field, invalid in [("triggering_actor", {"login": "other"}), ("head_branch", "feature/stale")]:
            saved = run[field]
            run[field] = invalid
            with self.assertRaises(rc.ReleaseError):
                evaluate()
            run[field] = saved
        run["head_sha"] = DISPATCH
        with self.assertRaises(rc.ReleaseError):
            evaluate()
        run["head_sha"] = SOURCE
        run["event"] = "push"
        with self.assertRaises(rc.ReleaseError):
            evaluate()
        run["event"] = "workflow_dispatch"
        jobs[0]["steps"][0]["conclusion"] = "skipped"
        with self.assertRaises(rc.ReleaseError):
            evaluate()
        jobs[0]["steps"][0]["conclusion"] = "success"
        with self.assertRaises(rc.ReleaseError):
            evaluate(["sha256:" + "2" * 64])


class ManifestTests(unittest.TestCase):
    def make_candidate(self, root: Path, version: str = "0.2.0") -> str:
        payload = root / "candidate"
        payload.mkdir()
        (payload / "drmLLMstudio.exe").write_bytes(b"candidate-exe")
        (payload / "README.md").write_text("candidate", encoding="utf-8")
        sums(payload, ["drmLLMstudio.exe", "README.md"])
        fast = root / "fast.json"
        production = root / "production.json"
        review = root / "review.json"
        write_json(fast, proof(SOURCE, ["fast", "native"]))
        write_json(production, proof(SOURCE, ["production", "profile"]))
        write_json(review, proof(SOURCE, ["review"]))
        result = rc.create_manifest(manifest_args(payload, [fast, production, review], version))
        return result["manifest_sha256"]

    def make_baseline(self, root: Path, version: str) -> tuple[Path, str, Path, Path]:
        baseline = root / "baseline"
        baseline.mkdir()
        (baseline / "drmLLMstudio.exe").write_bytes(b"baseline-exe")
        (baseline / "README.md").write_text("baseline", encoding="utf-8")
        sums(baseline, ["drmLLMstudio.exe", "README.md"])
        baseline_sha = rc.digest(baseline / "SHA256SUMS.txt")
        metadata = {"id": 99, "draft": False, "prerelease": False, "tag_name": f"v{version}"}
        before = root / "before.json"
        after = root / "after.json"
        write_json(before, metadata)
        write_json(after, metadata)
        return baseline, baseline_sha, before, after

    def test_manifest_roundtrip_tamper_extra_file_and_missing_gate(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest_sha = self.make_candidate(root)
            candidate = root / "candidate"
            manifest = rc.verify_manifest(candidate, manifest_sha, "drmLLMstudio", "cycle-1", SOURCE, "0.2.0")
            self.assertEqual(manifest["channel"], "RC")
            self.assertEqual(manifest["compilation"], "EXACTLY_ONCE_IN_PRODUCTION")
            (candidate / "drmLLMstudio.exe").write_bytes(b"tampered")
            with self.assertRaises(rc.ReleaseError):
                rc.verify_manifest(candidate, manifest_sha, "drmLLMstudio", "cycle-1", SOURCE, "0.2.0")
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest_sha = self.make_candidate(root)
            candidate = root / "candidate"
            (candidate / "extra.dll").write_bytes(b"extra")
            with self.assertRaises(rc.ReleaseError):
                rc.verify_manifest(candidate, manifest_sha, "drmLLMstudio", "cycle-1", SOURCE, "0.2.0")
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            payload = root / "candidate"
            payload.mkdir()
            (payload / "drmLLMstudio.exe").write_bytes(b"app")
            incomplete = root / "incomplete.json"
            write_json(incomplete, proof(SOURCE, ["fast"]))
            with self.assertRaises(rc.ReleaseError):
                rc.create_manifest(manifest_args(payload, [incomplete]))

    def test_stable_plan_same_hashes_rollback_cas_and_downgrade(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest_sha = self.make_candidate(root)
            baseline, baseline_sha, before, after = self.make_baseline(root, "0.1.0")
            output = root / "plan.json"
            plan = rc.create_plan(plan_args(root / "candidate", baseline, before, after, output, manifest_sha, baseline_sha))
            self.assertEqual(plan["status"], "DRY_RUN_PASS")
            self.assertTrue(plan["zero_rebuild"])
            self.assertTrue(plan["same_sha256"])
            self.assertEqual(plan["network_writes"], 0)
            self.assertEqual(plan["publication"], "NOT_RUN_DRY_RUN_ONLY")
            self.assertEqual(plan["rollback"]["status"], "PASS")
            candidate_hash = hashlib.sha256((root / "candidate" / "drmLLMstudio.exe").read_bytes()).hexdigest()
            self.assertEqual(plan["candidate_sha256"]["drmLLMstudio.exe"], candidate_hash)
            metadata = json.loads(after.read_text(encoding="utf-8"))
            write_json(after, dict(metadata, id=100))
            with self.assertRaises(rc.ReleaseError):
                rc.create_plan(plan_args(root / "candidate", baseline, before, after, output, manifest_sha, baseline_sha))
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest_sha = self.make_candidate(root)
            baseline, baseline_sha, before, after = self.make_baseline(root, "0.3.0")
            with self.assertRaises(rc.ReleaseError):
                rc.create_plan(plan_args(root / "candidate", baseline, before, after, root / "plan.json", manifest_sha, baseline_sha, "0.3.0"))


class WorkflowTests(unittest.TestCase):
    def test_baseline_cas_ignores_only_asset_download_counters(self):
        before = {"id": 12, "assets": [{"id": 10, "digest": "a", "download_count": 1}]}
        after = {"id": 12, "assets": [{"id": 10, "digest": "a", "download_count": 2}]}
        self.assertTrue(rc.same_release(before, after))
        for key, value in [("id", 11), ("digest", "b"), ("name", "replacement")]:
            self.assertFalse(rc.same_release(before, {"id": 12, "assets": [{**after["assets"][0], key: value}]}))
        self.assertFalse(rc.same_release(before, {**after, "id": 13}))

    def test_dispatch_and_verified_job_names(self):
        workflows = ROOT / ".github" / "workflows"
        candidate = (workflows / "rc-candidate.yml").read_text(encoding="utf-8")
        for name in ("rc-candidate", "stable-rc-dry-run", "stable-rc-publish"):
            text = (workflows / (name + ".yml")).read_text(encoding="utf-8")
            for guard in ("github.actor == github.repository_owner", "github.triggering_actor == github.repository_owner",
                          "github.ref == 'refs/heads/develop'", "inputs.release_command == 'Готовим релиз'", "inputs.source_sha == github.sha"):
                self.assertLess(text.index(guard), text.index("uses: actions/checkout"))
            self.assertIn("GH_TOKEN: ${{ github.token }}", text)
            self.assertIn("ref: ${{ github.sha }}", text)
            self.assertNotIn("ref: ${{ inputs.source_sha }}", text)
            if name != "rc-candidate":
                job = candidate.split("  rc:\n    name: ", 1)[1].splitlines()[0]
                self.assertIn(f"--job '{job}'", text)
        if "core-candidate.yml" in candidate:
            self.assertIn("--job 'Core / Windows'", candidate)

    def test_dev_is_cheap_and_cancels_superseded_pr_checks(self):
        text = (ROOT / ".github" / "workflows" / "dev-candidate.yml").read_text(encoding="utf-8")
        self.assertIn("- develop", text)
        self.assertIn("- 'feature/**'", text)
        self.assertIn("cancel-in-progress: true", text)
        self.assertIn("dev-check", text)
        for forbidden in ("cargo build", "cargo test", "cargo nextest", "npm ci", "gh release create"):
            self.assertNotIn(forbidden, text)

    def test_rc_reuses_one_production_run_and_dry_run_is_read_only(self):
        candidate = (ROOT / ".github" / "workflows" / "rc-candidate.yml").read_text(encoding="utf-8")
        stable = (ROOT / ".github" / "workflows" / "stable-rc-dry-run.yml").read_text(encoding="utf-8")
        self.assertEqual(candidate.count("actions/download-artifact@"), 2)
        self.assertEqual(candidate.count("artifact-ids:"), 2)
        self.assertNotIn("artifact-id:", candidate)
        self.assertEqual(candidate.count("run-id: ${{ inputs.production_run_id }}"), 2)
        self.assertIn("Create immutable RC manifest", candidate)
        self.assertIn("--proof review-proof.json", candidate)
        self.assertIn("--dispatch-sha", candidate)
        self.assertIn("pull-requests: read", candidate)
        self.assertIn("ref: ${{ github.sha }}", candidate)
        self.assertIn('test "$(git rev-parse HEAD)" = "$DRM_SOURCE_SHA"', candidate)
        self.assertNotIn("git fetch --no-tags origin", candidate)
        for gate in ("fast", "native", "production", "profile"):
            self.assertIn(f"--gate {gate}", candidate)
        for text in (candidate, stable):
            self.assertIn("workflow_dispatch:", text)
            self.assertIn("release_command:", text)
            for forbidden in ("cargo build", "cargo test", "npm ci", "gh release create", "gh release edit", "gh release upload", "contents: write"):
                self.assertNotIn(forbidden, text)
        self.assertIn("--expected-artifact-digest", stable)
        self.assertIn("--step 'Verify independent complete frozen aggregate review'", stable)
        self.assertIn("DRM_REVIEW_REVIEWER: ${{ vars.DRM_REVIEW_REVIEWER }}", candidate)
        self.assertIn("DRM_PHYSICAL_ACCEPTOR: ${{ vars.DRM_PHYSICAL_ACCEPTOR }}", candidate)
        self.assertNotIn("      review_reviewer:", candidate)
        self.assertIn("review_issue:", candidate)
        self.assertIn("baseline_manifest_sha256:", candidate)
        self.assertIn("artifact-ids:", stable)
        self.assertNotIn("artifact-id:", stable)
        self.assertIn("rc_release.py plan", stable)
        self.assertIn("baseline-after.json", stable)

    def test_protected_create_publication_has_global_lock_and_all_gates(self):
        actual = (ROOT / ".github" / "workflows" / "stable-rc-publish.yml").read_text(encoding="utf-8")
        desktop = (ROOT / ".github" / "workflows" / "desktop-candidate.yml").read_text(encoding="utf-8")
        self.assertIn("group: stable-publication-global", actual)
        self.assertIn("DRM_PUBLICATION_LOCK: stable-publication-global", actual)
        self.assertIn("physical_comment_id:", actual)
        self.assertIn("physical_evidence_sha256:", actual)
        self.assertIn("DRM_PHYSICAL_ACCEPTOR: ${{ vars.DRM_PHYSICAL_ACCEPTOR }}", actual)
        self.assertNotIn("      physical_acceptor:", actual)
        self.assertNotIn("physical_evidence_json:", actual)
        self.assertNotIn("rc_dispatch_sha:", actual)
        self.assertIn("issues: read", actual)
        self.assertIn("pull-requests: read", actual)
        self.assertIn("review_pr:", actual)
        self.assertIn("review_issue:", actual)
        self.assertIn("review_comment_id:", actual)
        self.assertIn("review_evidence_sha256:", actual)
        self.assertIn("baseline_sha:", actual)
        self.assertIn("DRM_REVIEW_REVIEWER: ${{ vars.DRM_REVIEW_REVIEWER }}", actual)
        self.assertNotIn("      review_reviewer:", actual)
        self.assertIn("verify-review", actual)
        self.assertIn("--physical-comment-id", actual)
        self.assertIn("--physical-proof-output physical-proof.json", actual)
        self.assertIn("--review-proof-output review-proof.json", actual)
        self.assertIn("rc_release.py publish", actual)
        self.assertEqual(actual.count("tools/engineering/rc_release.py"), 4)
        self.assertNotIn("tools/release/rc_release.py", actual)
        self.assertIn("--expected-artifact-digest", actual)
        self.assertIn("artifact-ids:", actual)
        self.assertNotIn("artifact-id:", actual)
        self.assertIn("--mode create", actual)
        self.assertIn("--primary-asset drmLLMstudio.exe", actual)
        self.assertIn("--baseline-manifest SHA256SUMS.txt", actual)
        publish = desktop.split("  publish:\n", 1)[1].split("  modular_package:\n", 1)[0]
        self.assertIn("group: stable-publication-global", publish)
        self.assertIn("gh release create", publish)
        for forbidden in ("cargo build", "cargo test", "npm ci"):
            self.assertNotIn(forbidden, actual)

    def test_nextest_is_pinned_prebuilt_with_exact_cache_key(self):
        text = (ROOT / ".github" / "workflows" / "core-candidate.yml").read_text(encoding="utf-8")
        self.assertNotIn("cargo install cargo-nextest", text)
        self.assertIn("cargo-nextest-0.9.100-x86_64-pc-windows-msvc.zip", text)
        self.assertIn("a201ee283a67c80cd879679947f4dde706a023e504677b5e8ee1f77b129a0ced", text)
        self.assertIn("Invoke-WebRequest", text)
        self.assertIn("Expand-Archive", text)
        block = text.split("      - name: Restore pinned prebuilt cargo-nextest archive\n", 1)[1].split("      - name: Workspace tests\n", 1)[0]
        self.assertNotIn("restore-keys:", block)
        self.assertEqual(text.count("restore-keys:"), 2)
        self.assertIn("cancel-in-progress: ${{ github.event_name != 'workflow_dispatch' }}", text)

    def test_legacy_routes_are_preserved_and_broad_compiled_fallbacks_are_disabled(self):
        desktop = (ROOT / ".github" / "workflows" / "desktop-candidate.yml").read_text(encoding="utf-8")
        self.assertNotIn("if: false &&", desktop)
        self.assertNotIn("desktop_v2", desktop)
        self.assertNotIn("drm-desktop-v2-", desktop)
        self.assertEqual(desktop.count("restore-keys:"), 2)
        self.assertIn("cancel-in-progress: ${{ github.event_name != 'workflow_dispatch' }}", desktop)
        preview = (ROOT / ".github" / "workflows" / "preview-fast.yml").read_text(encoding="utf-8")
        release = preview.split("  preview-release:\n", 1)[1]
        self.assertNotIn("if: false &&", release)
        self.assertIn("gh release create", release)


if __name__ == "__main__":
    unittest.main()
