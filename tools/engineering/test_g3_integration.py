"""Protect the main cache boundaries and extra PR checks on the combined tree."""
from pathlib import Path
import json
import re
import unittest

WORKFLOWS = Path(__file__).resolve().parents[2] / ".github" / "workflows"


def workflow(name):
    return (WORKFLOWS / (name + ".yml")).read_text(encoding="utf-8")


class IntegrationTests(unittest.TestCase):
    def test_compiled_cache_requires_exact_revision_and_image(self):
        for name in ("llama-native", "vulkan-candidate", "sandbox-compat"):
            with self.subTest(workflow=name):
                steps = re.split(r"^      - ", workflow(name), flags=re.M)
                compiled = [step for step in steps if "key: drm-private-" in step]
                self.assertTrue(compiled)
                for step in compiled:
                    self.assertRegex(step, r"key: drm-private-.*steps\..*\.outputs\..*"
                                           r"-\$\{\{ github.ref \}\}-\$\{\{ github.sha \}\}\s*$")
                    self.assertNotIn("restore-keys:", step)
                    self.assertIn("/dv" if name == "vulkan-candidate" else "target", step)

    def test_core_cache_reads_main_only_by_exact_key_and_saves_to_ref(self):
        steps = re.split(r"^      - ", workflow("core-candidate"), flags=re.M)
        primary = [step for step in steps if "id: core_target" in step]
        main = [step for step in steps if "id: core_main_target" in step]
        save = [step for step in steps if "name: Save compiled core outputs for this ref" in step]
        timestamps = [step for step in steps if "name: Restore verified source timestamps" in step]
        self.assertEqual(len(primary), 1)
        self.assertEqual(len(main), 1)
        self.assertEqual(len(save), 1)
        self.assertEqual(len(timestamps), 1)
        primary = primary[0]
        main = main[0]
        save = save[0]
        timestamps = timestamps[0]
        self.assertIn("actions/cache/restore@", primary)
        self.assertIn("hashFiles(", primary)
        self.assertIn("steps.runner_image.outputs.image", primary)
        self.assertIn("${{ github.ref }}", primary)
        self.assertNotIn("github.sha", primary)
        self.assertNotIn("refs/heads/main", primary)
        self.assertIn("restore-keys:", primary)
        self.assertIn("github.event_name == 'pull_request'", main)
        self.assertIn("steps.core_target.outputs.cache-hit != 'true'", main)
        self.assertIn("steps.core_target.outputs.cache-matched-key == ''", main)
        self.assertIn("actions/cache/restore@", main)
        self.assertIn("refs/heads/main", main)
        self.assertNotIn("restore-keys:", main)
        self.assertNotIn("github.sha", main)
        primary_key = re.search(r"(?m)^\s*key: (drm-private-v1-core-.*)$", primary).group(1)
        main_key = re.search(r"(?m)^\s*key: (drm-private-v1-core-.*)$", main).group(1)
        primary_prefix, primary_hash = primary_key.split("-${{ github.ref }}-", 1)
        main_prefix, main_hash = main_key.split("-refs/heads/main-", 1)
        self.assertEqual(primary_prefix, main_prefix)
        self.assertEqual(primary_hash, main_hash)
        self.assertIn("success()", save)
        self.assertIn("steps.core_target.outputs.cache-hit != 'true'", save)
        self.assertIn("key: ${{ steps.core_target.outputs.cache-primary-key }}", save)
        self.assertNotIn("refs/heads/main", save)
        self.assertNotIn("steps.core_main_target.outputs.cache-hit", save)
        self.assertIn("steps.core_target.outputs.cache-hit == 'true' || steps.core_main_target.outputs.cache-hit == 'true'", timestamps)

    def test_core_main_read_policy_is_synchronized(self):
        root = WORKFLOWS.parents[1]
        manifest = json.loads((root / ".github/ci/environment.json").read_text(encoding="utf-8"))
        policy = manifest["cache"]["compiled"]
        readme = (root / ".github/ci/README.md").read_text(encoding="utf-8")
        for text in (policy, readme):
            self.assertIn("refs/heads/main", text)
            self.assertIn("PR saves remain ref-scoped", text)
            self.assertIn("runner", text)
            self.assertIn("Rust", text)
            self.assertIn("workflow", text)
            self.assertIn("environment", text)
        self.assertNotIn("no cross-ref fallback", policy)
        script = (root / ".github/ci/check_environment.py").read_text(encoding="utf-8")
        self.assertIn("drm-worker-v3-", script)
        self.assertNotIn("drm-worker-v1-", script)

    def test_desktop_content_addressed_cache(self):
        steps = re.split(r"^      - ", workflow("desktop-candidate"), flags=re.M)
        desktop = [step for step in steps if "key: drm-desktop-v3-" in step]
        self.assertTrue(desktop)
        for step in desktop:
            self.assertIn("steps.runner_image.outputs.image", step)
            self.assertIn("hashFiles(", step)
            self.assertNotIn("github.sha", step)
            self.assertIn("hashFiles(", step)
        self.assertTrue(any("            drm-desktop-v2-1.100.1-${{ steps.runner_image.outputs.image }}-\n" in step for step in desktop))
        executable = [step for step in steps if "key: drm-desktop-exe-v3-" in step or "key: drm-desktop-exe-v2-" in step]
        self.assertTrue(any("key: drm-desktop-exe-v3-" in step for step in executable))
        for step in executable:
            self.assertNotIn("restore-keys:", step)
            self.assertIn("steps.desktop_config.outputs.desktop", step)
            self.assertIn("steps.native_config.outputs.worker", step)
            self.assertIn("apps/desktop/src-tauri/binaries/*.exe", step)
            self.assertNotIn("desktop-candidate.yml", step)
        worker = [step for step in steps if "key: drm-worker-v3-" in step]
        self.assertEqual(len(worker), 2)
        keys = []
        for step in worker:
            self.assertNotIn("restore-keys:", step)
            self.assertIn("steps.runner_image.outputs.image", step)
            self.assertIn("tools/llama-native/**", step)
            self.assertIn("crates/drm-llm/**", step)
            self.assertNotIn("'crates/**'", step)
            self.assertIn("1.100.1", step)
            self.assertIn("tools/llama-native/**", step)
            self.assertIn("steps.native_config.outputs.worker", step)
            self.assertIn("native-cache-identity.py", step)
            self.assertNotIn("desktop-candidate.yml", step)
            self.assertIn("drm-stdio-local-worker.exe", step)
            keys.append(re.search(r"(?m)^\s*key: (drm-worker-v3-.*)$", step).group(1))
        self.assertEqual(keys[0], keys[1])

    def test_native_probes_only_restore_downloads(self):
        for name in ("r1-native-acceptance", "cancel-webview"):
            with self.subTest(workflow=name):
                source = workflow(name)
                self.assertIn("drm-shared-v1-windows-x64-cargo-", source)
                self.assertIn("~/.cargo/registry/cache", source)
                self.assertRegex(source, r"fetch .*--locked.*--offline")
                self.assertNotIn("actions/cache/save", source)
                self.assertNotIn("drm-private-", source)
        self.assertIn("npm ci --prefer-offline", workflow("cancel-webview"))
        for name in ("llama-native", "r1-native-acceptance", "vulkan-candidate"):
            self.assertIn('GGML_CCACHE: "OFF"', workflow(name))

    def test_extra_evidence_is_manual(self):
        for name in ("engineering-ab-cache", "cancel-webview", "r1-native-acceptance"):
            with self.subTest(workflow=name):
                self.assertRegex(workflow(name), r"(?m)^  workflow_dispatch:")

    def test_desktop_portable_remains_release_locked(self):
        """Portable replaces NSIS by owner decision, not protected GGUF admission."""
        import json
        root = WORKFLOWS.parents[1]
        config = json.loads((root / "apps/desktop/src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
        self.assertFalse(config["bundle"]["active"])
        self.assertEqual(config["bundle"]["targets"], [])
        desktop = workflow("desktop-candidate")
        self.assertNotIn("--bundles nsis", desktop)
        self.assertIn("npm ci --prefer-offline", desktop)
        self.assertIn("name: drmLLMstudio-Portable", desktop)
        self.assertIn("sha256sum -c SHA256SUMS.txt", desktop)
        self.assertIn("Assert-PortableFiles", desktop)
        self.assertIn("gh release create \"$tag\" drmLLMstudio.exe drm-stdio-local-worker.exe README.md SHA256SUMS.txt", desktop)
        self.assertNotIn("Compress-Archive -Path desktop-artifact", desktop)
        self.assertIn("--self-check", desktop)
        self.assertIn("test_portable_update.ps1", desktop)

    def test_skin_studio_release_asset_is_separate_from_portable(self):
        root = WORKFLOWS.parents[1]
        desktop = workflow("desktop-candidate")
        self.assertIn("name: drmSkinStudio-Portable", desktop)
        self.assertIn("desktop-artifact/drmSkinStudio.zip", desktop)
        self.assertIn("desktop-artifact/drmSkinStudio.zip.sha256", desktop)
        self.assertIn("sha256sum -c drmSkinStudio.zip.sha256", desktop)
        self.assertIn("SHA256SUMS.txt drmSkinStudio.zip drmSkinStudio.zip.sha256 --draft --target", desktop)
        publish = desktop.split("  publish:\n", 1)[1].split("  modular_package:\n", 1)[0]
        self.assertIn("name: drmSkinStudio-Portable", publish)
        preview = desktop.split("  publish_preview:\n", 1)[1].split("  accept_preview_update:\n", 1)[0]
        self.assertNotIn("drmSkinStudio.zip", preview)
        portable = (root / "apps/desktop/src-tauri/src/portable_update.ps1").read_text(encoding="utf-8")
        self.assertIn("$script:PortableNames = @('drmLLMstudio.exe','drm-stdio-local-worker.exe','README.md','SHA256SUMS.txt')", portable)
        updater_test = (root / "apps/desktop/scripts/test_portable_update.ps1").read_text(encoding="utf-8")
        self.assertIn("optional Skin Studio assets stay outside Portable inventory", updater_test)

    def test_stable_publish_hold_precedes_release_mutations(self):
        root = WORKFLOWS.parents[1]
        desktop = workflow("desktop-candidate")
        publish = desktop.split("  publish:\n", 1)[1].split("  modular_package:\n", 1)[0]
        marker = "<!-- stable-publish: hold -->"
        notes = (root / "docs/releases/v0.1.20.md").read_text(encoding="utf-8")
        convention = (root / "docs/releases/README.md").read_text(encoding="utf-8")
        self.assertIn(marker, notes.splitlines())
        self.assertIn(marker, convention)
        guard = "grep -Fxq '<!-- stable-publish: hold -->' \"$notes_file\""
        self.assertIn(guard, publish)
        self.assertLess(publish.index(guard), publish.index("gh release create"))
        self.assertLess(publish.index(guard), publish.index("gh release edit"))
        self.assertIn("no release created", publish)

    def test_modular_channel_candidate_keeps_skin_outside_updater_inventory(self):
        root = WORKFLOWS.parents[1]
        desktop = workflow("desktop-candidate")
        branch = "vibe/modular-channel-skin-4b21c1"
        identity = desktop.split("      - name: Identify exact published build tag\n", 1)[1].split("      - name: Identify desktop executable configuration\n", 1)[0]
        self.assertEqual(identity.count(branch), 2)
        modular = desktop.split("  modular_package:\n", 1)[1].split("  publish_preview:\n", 1)[0]
        self.assertIn(branch, modular)
        self.assertIn("name: drmSkinStudio-Portable", modular)
        self.assertIn("--skin skin-input", modular)
        self.assertIn("sha256sum -c drmSkinStudio.zip.sha256", modular)
        publish = desktop.split("  publish_modular_preview:\n", 1)[1].split("  accept_modular_preview_update:\n", 1)[0]
        self.assertNotIn(branch, publish.split("    steps:", 1)[0])
        self.assertIn("sha256sum -c drmSkinStudio.zip.sha256", publish)
        self.assertIn("drm-shaders.pack drmSkinStudio.zip drmSkinStudio.zip.sha256 --draft", publish)
        accept = desktop.split("  accept_modular_preview_update:\n", 1)[1]
        self.assertNotIn(branch, accept.split("    steps:", 1)[0])
        self.assertIn("apps/desktop/scripts/accept_modular_release.ps1 -BaselineTag 'preview-v0.1.17-716' -TargetTag $tag", accept)
        self.assertNotIn("Apply-Portable $root", accept)
        updater_path = root / "apps/desktop/src-tauri/src/portable_update.ps1"
        self.assertTrue(updater_path.read_bytes().startswith(b"\xef\xbb\xbf"))
        updater = updater_path.read_text(encoding="utf-8")
        self.assertIn("$modularChannel", updater)
        self.assertIn("'^preview-modular-v'", updater)
        self.assertIn("Modular Preview не опубликован; модульные файлы не изменены.", updater)
        rust = (root / "apps/desktop/src-tauri/src/portable_update.rs").read_text(encoding="utf-8")
        self.assertIn("result.message.is_empty()", rust)

    def test_skin_studio_package_and_launcher_contract(self):
        root = WORKFLOWS.parents[1]
        package = (root / "packages/visual/skin/standalone/package.ps1").read_text(encoding="utf-8")
        package_test = (root / "apps/desktop/scripts/test_skin_studio_package.ps1").read_text(encoding="utf-8")
        server = (root / "packages/visual/skin/standalone/serve.ps1").read_text(encoding="utf-8")
        desktop = workflow("desktop-candidate")
        self.assertIn("Add-Type -AssemblyName System.IO.Compression\n", package)
        self.assertIn("Add-Type -AssemblyName System.IO.Compression.FileSystem", package)
        self.assertIn("Add-Type -AssemblyName System.IO.Compression\n", package_test)
        self.assertIn("function Get-RawHttpStatus", package_test)
        self.assertLess(package.index("Add-Type -AssemblyName System.IO.Compression\n"), package.index("[IO.Compression.ZipArchiveMode]"))
        for name in ("app.css", "app.js", "index.html", "BUILD-INFO.json", "SHA256SUMS.txt", "drmSkinStudio.zip.sha256"):
            self.assertIn(name, package)
        self.assertIn("LastWriteTime", package)
        self.assertIn("test_skin_studio_package.ps1", desktop)
        self.assertIn("DRM_SOURCE_SHA: ${{ github.event.pull_request.head.sha || github.sha }}", desktop)
        self.assertIn("-SourceSha $env:DRM_SOURCE_SHA", desktop)
        package_step = desktop.split("      - name: Package standalone Skin Studio\n", 1)[1].split("      - name: Verify the emitted Portable files", 1)[0]
        self.assertNotIn("$env:GITHUB_SHA", package_step)
        self.assertIn("[Net.IPAddress]::Loopback", server)
        self.assertNotIn("[Net.IPAddress]::Any", server)
        self.assertNotIn("0.0.0.0", server)
        for path in ("'/index.html'", "'/app.js'", "'/app.css'"):
            self.assertIn(path, server)
        build = (root / "packages/visual/skin/standalone/build.mjs").read_text(encoding="utf-8")
        self.assertIn("minify: true", build)
        self.assertIn("process.env.NODE_ENV", build)
        self.assertIn('JSON.stringify("production")', build)
        browser_test = (root / "packages/visual/tests/skin-studio-browser.py").read_text(encoding="utf-8")
        self.assertNotIn("wait_for_function(", browser_test)
        index = (root / "packages/visual/skin/standalone/index.html").read_text(encoding="utf-8")
        self.assertIn('http-equiv="Content-Security-Policy"', index)
        self.assertIn("connect-src 'none'", index)
        self.assertIn("connect-src 'none'", server)
        config = json.loads((root / "apps/desktop/src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
        self.assertEqual(config["version"], "0.1.20")
        notes = (root / "docs/releases/v0.1.20.md").read_text(encoding="utf-8")
        self.assertIn("drmSkinStudio.zip", notes)
        self.assertIn("Portable updater", notes)

    def test_inference_still_requires_verified_release_admission(self):
        """Never bypass the trusted launcher with an arbitrary model path."""
        root = WORKFLOWS.parents[1]
        host = (root / "apps/desktop/src-tauri/src/main.rs").read_text(encoding="utf-8")
        self.assertIn("ram_bytes: 0", host)
        self.assertIn("inference_available: self.1.available()", host)
        self.assertIn("mod local_inference;", host)
        self.assertIn("prepare_protected_release", host)
        self.assertNotIn("Command::Generate", host)
