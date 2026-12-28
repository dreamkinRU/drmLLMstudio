from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / ".github" / "workflows" / "modular-publish.yml"
VERIFY = ROOT / "apps" / "desktop" / "scripts" / "verify_modular_candidate.ps1"
ACCEPT = ROOT / "apps" / "desktop" / "scripts" / "accept_modular_release.ps1"
UPDATER = ROOT / "apps" / "desktop" / "src-tauri" / "src" / "portable_update.ps1"
SOURCE = "ebb1389c9bae9424e8907a6a2926a53ac4cc0766"
TREE = "2504bf848324e5a87fd61d0538d3311ed89a7a24"
TAG = "preview-modular-v0.1.20-745"


class ModularPublishWorkflowTests(unittest.TestCase):
    def setUp(self):
        self.text = WORKFLOW.read_text(encoding="utf-8")

    def test_publish_and_accept_require_explicit_manual_confirmation(self):
        self.assertNotRegex(self.text, r"(?m)^  (pull_request|push):")
        self.assertIn("workflow_dispatch:", self.text)
        self.assertIn("confirm_publish:", self.text)
        self.assertIn("default: false", self.text)
        self.assertIn("cancel-in-progress: false", self.text)
        condition = "github.event_name == 'workflow_dispatch' && inputs.confirm_publish == true && inputs.confirm_accept == false && github.ref == 'refs/heads/main'"
        self.assertEqual(self.text.count(condition), 2)
        publish = self.text.split("  publish:\n", 1)[1].split("  accept:\n", 1)[0]
        accept = self.text.split("  accept:\n", 1)[1].split("  accept_existing:\n", 1)[0]
        self.assertIn("needs: verify", publish)
        self.assertIn("needs: publish", accept)
        self.assertNotIn("pull_request_target", self.text)
        self.assertNotIn("--latest=true", self.text)

    def test_manual_verify_uses_exact_artifact_identity(self):
        verify = self.text.split("  verify:\n", 1)[1].split("  publish:\n", 1)[0]
        verification = verify.split("      - name: Parse modular acceptance script\n", 1)[1]
        self.assertNotIn("inputs.confirm_publish == true", verification)
        self.assertNotIn("inputs.confirm_accept == true", verification)
        self.assertIn("Parse modular acceptance script", verify)
        self.assertIn("verify_modular_candidate.ps1", verify)
        for value in (
            "17807633269",
            "51682554532",
            TAG,
            SOURCE,
            TREE,
            "sha256:7a0db5e7daaca63b86c5c7217175d6f8557b72252867a9ab59eef978e6f4db7a",
            "fd02a6c3a26d9d4b53149a4eddffb033b104474565bc82ca481b3f19205d6ae7",
            "7aee00bb50248093bd6e89270bb0de7586438a6cc96b49d21925f5b955aa8ce4",
        ):
            self.assertIn(value, self.text)

    def test_main_gate_uses_exact_dispatch_sha_without_self_reference(self):
        inputs = self.text.split("    inputs:\n", 1)[1].split("\n\nconcurrency:", 1)[0]
        self.assertIn("expected_main_sha:", inputs)
        self.assertIn("required: true", inputs)
        self.assertIn("type: string", inputs)
        self.assertNotIn("HEAD^{tree}", self.text)
        self.assertEqual(self.text.count(f"git rev-parse '{SOURCE}^{{tree}}'"), 2)
        self.assertEqual(self.text.count("gh api repos/dreamkinRU/drmLLMstudio/commits/main"), 5)
        verify = self.text.split("  verify:\n", 1)[1].split("  publish:\n", 1)[0]
        publish = self.text.split("  publish:\n", 1)[1].split("  accept:\n", 1)[0]
        accept = self.text.split("  accept:\n", 1)[1].split("  accept_existing:\n", 1)[0]
        accept_existing = self.text.split("  accept_existing:\n", 1)[1]
        for section in (verify, publish, accept, accept_existing):
            self.assertIn("EXPECTED_MAIN_SHA: ${{ inputs.expected_main_sha }}", section)
            self.assertIn("gh api repos/dreamkinRU/drmLLMstudio/commits/main", section)
        self.assertIn("if [[ \"${DISPATCH_REF}\" == 'refs/heads/main' ]]", verify)
        mutation = publish.split("      - name: Publish approved modular Preview\n", 1)[1]
        self.assertLess(mutation.index("commits/main"), mutation.index("gh release create"))
        for section in (accept, accept_existing):
            self.assertIn("test \"${DISPATCH_SHA}\" = \"${EXPECTED_MAIN_SHA}\"", section)

    def test_existing_pr_job_verifies_without_publish(self):
        desktop = (ROOT / ".github" / "workflows" / "desktop-candidate.yml").read_text(encoding="utf-8")
        job = desktop.split("  modular_publish_verify:\n", 1)[1]
        self.assertIn("github.head_ref == 'vibe/modular-publish-4b21c1'", job.split("    steps:", 1)[0])
        self.assertIn("verify_modular_candidate.ps1", job)
        self.assertNotIn("gh release create", job)

    def test_release_contains_exact_13_files_and_never_becomes_latest(self):
        create = next(line for line in self.text.splitlines() if "gh release create" in line)
        expected = {
            "drmLLMstudio.exe", "drm-stdio-local-worker.exe", "README.md", "SHA256SUMS.txt",
            "ggml-base.dll", "ggml-cpu.dll", "ggml-vulkan.dll", "ggml.dll",
            "llama-common.dll", "llama.dll", "drm-shaders.pack",
            "drmSkinStudio.zip", "drmSkinStudio.zip.sha256",
        }
        self.assertEqual(len(expected), 13)
        for name in expected:
            self.assertIn(name, create)
        self.assertIn("--draft --prerelease --target", create)
        self.assertIn(SOURCE, create)
        self.assertIn("--draft=false --prerelease --latest=false", self.text)
        self.assertIn("Refusing to overwrite an existing modular release", self.text)

    def test_existing_and_new_acceptance_reuse_one_script(self):
        desktop = (ROOT / ".github" / "workflows" / "desktop-candidate.yml").read_text(encoding="utf-8")
        existing = desktop.split("  accept_modular_preview_update:\n", 1)[1]
        self.assertIn("apps/desktop/scripts/accept_modular_release.ps1 -BaselineTag 'preview-v0.1.17-716' -TargetTag $tag", existing)
        self.assertNotIn("Apply-Portable $root", existing)
        manual = self.text.split("  accept:\n", 1)[1].split("  accept_existing:\n", 1)[0]
        self.assertIn("-BaselineTag 'preview-modular-v0.1.17-722'", manual)
        self.assertIn("-TargetTag 'preview-modular-v0.1.20-745'", manual)
        script = ACCEPT.read_text(encoding="utf-8")
        for marker in ("Prepare-Portable", "Apply-Portable", "Restore-PortableFiles", "--verify-build-tag", "MODULAR_ACCEPTANCE_PASS"):
            self.assertIn(marker, script)
        stable = desktop.split("  publish:\n", 1)[1].split("  modular_package:\n", 1)[0]
        self.assertIn("check_release_ready.py", stable)
        self.assertNotIn("using default notes", stable)

    def test_accept_script_preserves_script_runtime_inventory(self):
        script = ACCEPT.read_text(encoding="utf-8")
        self.assertIn("$rollbackRuntimeNames = @($script:PortableNames[1]) + $script:RuntimeNames", script)
        self.assertIn("foreach ($name in $rollbackRuntimeNames)", script)
        self.assertNotRegex(script, r"(?im)^\s*\$runtimeNames\s*=")

    def test_rollback_download_uses_accept_source_root(self):
        script = ACCEPT.read_text(encoding="utf-8")
        self.assertIn("$acceptSourceRoot = $root", script)
        rollback = script.split("$null = Stage-ChangedFiles $rollback $next {", 1)[1].split("}", 1)[0]
        self.assertIn("Join-Path $acceptSourceRoot $name", rollback)
        self.assertNotIn("Join-Path $root $name", rollback)

    def test_accept_existing_is_non_mutating_and_verifies_exact_release(self):
        condition = "github.event_name == 'workflow_dispatch' && inputs.confirm_accept == true && inputs.confirm_publish == false && github.ref == 'refs/heads/main'"
        self.assertEqual(self.text.count(condition), 1)
        self.assertEqual(self.text.count("inputs.confirm_accept == false"), 2)
        verify = self.text.split("  verify:\n", 1)[1].split("  publish:\n", 1)[0]
        self.assertIn("Reject conflicting publish and accept modes", verify)
        self.assertIn("if: inputs.confirm_publish == true && inputs.confirm_accept == true", verify)
        resume = self.text.split("  accept_existing:\n", 1)[1]
        self.assertIn("needs: verify", resume)
        self.assertNotIn("contents: write", resume)
        self.assertNotIn("gh release create", resume)
        self.assertNotIn("gh release edit", resume)
        self.assertEqual(self.text.count("gh release create"), 1)
        self.assertEqual(self.text.count("gh release edit"), 1)
        for marker in (
            "gh release download 'preview-modular-v0.1.20-745'",
            "len(release['assets']) != 13",
            "58c991c3e91c73ab1dc3379a709fbf77df57b4973adecca98677f89aa68f6baf",
            "fd02a6c3a26d9d4b53149a4eddffb033b104474565bc82ca481b3f19205d6ae7",
            "7aee00bb50248093bd6e89270bb0de7586438a6cc96b49d21925f5b955aa8ce4",
            "Verify existing modular release files",
            "EXISTING_MODULAR_MANIFEST_SHA_PASS",
            "verify_modular_candidate.ps1 -Root $releaseCheck",
            "Existing modular release download failed",
            "EXISTING_MODULAR_RELEASE_IDENTITY_PASS",
            "accept_modular_release.ps1",
        ):
            self.assertIn(marker, resume)
        self.assertNotIn('find "$release_check"', resume)
        self.assertNotIn("sha256sum -c SHA256SUMS.txt", resume)
        self.assertIn("$manifestHash -ine '58c991c3e91c73ab1dc3379a709fbf77df57b4973adecca98677f89aa68f6baf'", resume)
        self.assertNotIn("$manifestHash -cne", resume)
        download = resume.split("gh release download 'preview-modular-v0.1.20-745'", 1)[1]
        self.assertLess(download.index("LASTEXITCODE"), download.index("verify_modular_candidate.ps1"))

    def test_manifest_mismatch_reports_runtime_identity(self):
        script = UPDATER.read_text(encoding="utf-8")
        for marker in (
            "hashes=$($hashes.Count)",
            "inventory=$($inventory.Count)",
            "modules=$($modules.Count)",
            "assets=$($release.assets.Count)",
            "tag=$tag",
            "manifestSha256=$manifestReadbackHash",
        ):
            self.assertIn(marker, script)

    def test_ci_engineering_includes_modular_publish_contract(self):
        core = (ROOT / ".github" / "workflows" / "core-candidate.yml").read_text(encoding="utf-8")
        self.assertIn("test_modular_publish_workflow", core)

    def test_powershell_success_does_not_depend_on_stale_native_exit_code(self):
        desktop = (ROOT / ".github" / "workflows" / "desktop-candidate.yml").read_text(encoding="utf-8")
        for source in (self.text, desktop):
            lines = source.splitlines()
            for index, line in enumerate(lines):
                if ("./apps/desktop/scripts/verify_modular_candidate.ps1" in line or "./apps/desktop/scripts/accept_modular_release.ps1" in line) and index + 1 < len(lines):
                    self.assertNotIn("LASTEXITCODE", lines[index + 1])

    def test_candidate_verifier_checks_inventory_identity_and_executable(self):
        script = VERIFY.read_text(encoding="utf-8")
        for marker in (
            "$actualNames.Count -ne 13",
            "$manifest.Count -ne 10",
            "$lines.Count -ne 7",
            "$ExpectedSourceSha",
            "$ExpectedTag",
            "$ExpectedExeSha",
            "$ExpectedSkinSha",
            "--self-check",
            "--verify-build-tag",
            "MODULAR_CANDIDATE_VERIFY_PASS",
        ):
            self.assertIn(marker, script)


if __name__ == "__main__":
    unittest.main()
