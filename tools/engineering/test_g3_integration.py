"""Protect the main cache boundaries and extra PR checks on the combined tree."""
from pathlib import Path
import re
import unittest

WORKFLOWS = Path(__file__).resolve().parents[2] / ".github" / "workflows"


def workflow(name):
    return (WORKFLOWS / (name + ".yml")).read_text(encoding="utf-8")


class IntegrationTests(unittest.TestCase):
    def test_compiled_cache_requires_exact_revision_and_image(self):
        for name in ("core-candidate", "desktop-candidate", "llama-native",
                     "vulkan-candidate", "sandbox-compat"):
            with self.subTest(workflow=name):
                steps = re.split(r"^      - ", workflow(name), flags=re.M)
                compiled = [step for step in steps if "key: drm-private-" in step]
                self.assertTrue(compiled)
                for step in compiled:
                    self.assertRegex(step, r"key: drm-private-.*steps\..*\.outputs\..*"
                                           r"-\$\{\{ github.ref \}\}-\$\{\{ github.sha \}\}\s*$")
                    self.assertNotIn("restore-keys:", step)
                    self.assertIn("/dv" if name == "vulkan-candidate" else "target", step)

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

    def test_extra_evidence_runs_on_main_pr(self):
        for name in ("engineering-ab-cache", "cancel-webview", "r1-native-acceptance"):
            with self.subTest(workflow=name):
                self.assertRegex(workflow(name), r"(?m)^  pull_request:\n    branches: \[main[,\]]")
