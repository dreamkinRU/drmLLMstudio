"""Protect the main cache boundaries and extra PR checks on the combined tree."""
from pathlib import Path
import re
import unittest

WORKFLOWS = Path(__file__).resolve().parents[2] / ".github" / "workflows"


def workflow(name):
    return (WORKFLOWS / (name + ".yml")).read_text(encoding="utf-8")


class IntegrationTests(unittest.TestCase):
    def test_compiled_cache_requires_exact_revision_and_image(self):
        for name in ("core-candidate", "llama-native",
                     "vulkan-candidate", "sandbox-compat"):
            with self.subTest(workflow=name):
                steps = re.split(r"^      - ", workflow(name), flags=re.M)
                compiled = [step for step in steps if "key: drm-private-" in step]
                self.assertTrue(compiled)
                for step in compiled:
                    if name == "core-candidate":
                        self.assertIn("hashFiles(", step)
                        self.assertIn("steps.runner_image.outputs.image", step)
                        self.assertNotIn("github.sha", step)
                        self.assertIn("restore-keys:", step)
                        self.assertIn("drm-private-v1-core-1.85.0-${{ steps.runner_image.outputs.image }}-${{ github.ref }}-", step)
                    else:
                        self.assertRegex(step, r"key: drm-private-.*steps\..*\.outputs\..*"
                                               r"-\$\{\{ github.ref \}\}-\$\{\{ github.sha \}\}\s*$")
                        self.assertNotIn("restore-keys:", step)
                    self.assertIn("/dv" if name == "vulkan-candidate" else "target", step)

    def test_desktop_content_addressed_cache(self):
        steps = re.split(r"^      - ", workflow("desktop-candidate"), flags=re.M)
        desktop = [step for step in steps if "key: drm-desktop-v2-" in step]
        self.assertTrue(desktop)
        for step in desktop:
            self.assertIn("steps.runner_image.outputs.image", step)
            self.assertIn("hashFiles(", step)
            self.assertNotIn("github.sha", step)
            self.assertIn("hashFiles(", step)
        self.assertTrue(any("            drm-desktop-v2-1.100.1-${{ steps.runner_image.outputs.image }}-\n" in step for step in desktop))
        executable = [step for step in steps if "key: drm-desktop-exe-v2-" in step]
        self.assertTrue(executable)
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

    def test_inference_still_requires_verified_release_admission(self):
        """Never bypass the trusted launcher with an arbitrary model path."""
        root = WORKFLOWS.parents[1]
        host = (root / "apps/desktop/src-tauri/src/main.rs").read_text(encoding="utf-8")
        self.assertIn("ram_bytes: 0", host)
        self.assertIn("inference_available: self.1.available()", host)
        self.assertIn("mod local_inference;", host)
        self.assertIn("prepare_protected_release", host)
        self.assertNotIn("Command::Generate", host)
