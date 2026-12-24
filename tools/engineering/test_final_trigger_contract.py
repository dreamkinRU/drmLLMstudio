"""Guard the two automatic product workflows."""
from pathlib import Path
import re
import unittest
from ci_evidence import REQUIRED_GATES

ROOT = Path(__file__).resolve().parents[2] / ".github" / "workflows"

class FinalTriggerContractTests(unittest.TestCase):
    def test_two_automatic_workflows(self):
        active = set()
        for path in ROOT.glob("*.yml"):
            source = path.read_text(encoding="utf-8")
            if re.search(r"(?m)^  (pull_request|push):", source):
                active.add(path.stem)
        self.assertEqual(active, {"core-candidate", "desktop-candidate"})
        self.assertEqual(set(REQUIRED_GATES.values()), {"fast", "production"})

    def test_diagnostics_are_manual(self):
        for name in ("engineering-ci-final", "engineering-ci-evidence", "cancel-webview", "r1-native-acceptance", "vulkan-candidate", "shader-acceptance"):
            source = (ROOT / (name + ".yml")).read_text(encoding="utf-8")
            self.assertRegex(source, r"(?m)^  workflow_dispatch:")
            self.assertNotRegex(source, r"(?m)^  (pull_request|push):")
