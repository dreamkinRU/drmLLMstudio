"""Guard automatic product workflows and their trusted scope routing."""
from pathlib import Path
import re
import unittest
from ci_evidence import REQUIRED_GATES

ROOT = Path(__file__).resolve().parents[2] / ".github" / "workflows"

class FinalTriggerContractTests(unittest.TestCase):
    def test_automatic_workflows(self):
        active = set()
        for path in ROOT.glob("*.yml"):
            source = path.read_text(encoding="utf-8")
            if re.search(r"(?m)^  (pull_request|push):", source):
                active.add(path.stem)
        self.assertEqual(active, {"core-candidate", "desktop-candidate", "scope-candidate"})
        self.assertEqual(set(REQUIRED_GATES.values()), {"fast", "production"})

    def test_scope_route_and_full_workflow_gates(self):
        scope = (ROOT / "scope-candidate.yml").read_text(encoding="utf-8")
        self.assertIn("cancel-in-progress: false", scope)
        self.assertIn("python \"$trusted\" run", scope)
        self.assertIn("git show \"$DRM_BASE_SHA:tools/engineering/scope_gate.py\"", scope)
        self.assertNotIn("python tools/engineering/scope_gate.py", scope)
        for name in ("core-candidate", "desktop-candidate"):
            source = (ROOT / (name + ".yml")).read_text(encoding="utf-8")
            with self.subTest(workflow=name):
                self.assertIsNone(re.search(r"(?m)^    paths(-ignore)?:", source))
                self.assertIn("python \"$trusted\" classify", source)
                self.assertIn("git show \"$DRM_BASE_SHA:tools/engineering/scope_gate.py\"", source)
                self.assertNotIn("python tools/engineering/scope_gate.py", source)
                self.assertIn("needs.scope.outputs.full == 'true'", source)

    def test_diagnostics_are_manual(self):
        for name in ("engineering-ci-final", "engineering-ci-evidence", "cancel-webview", "r1-native-acceptance", "vulkan-candidate", "shader-acceptance", "modular-publish"):
            source = (ROOT / (name + ".yml")).read_text(encoding="utf-8")
            self.assertRegex(source, r"(?m)^  workflow_dispatch:")
            self.assertNotRegex(source, r"(?m)^  (pull_request|push):")
