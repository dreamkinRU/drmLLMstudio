import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class ProcessContractTests(unittest.TestCase):
    def test_engineering_discovery_runs_once_in_diagnostic(self):
        source = (ROOT / ".github/workflows/agent-diagnostic.yml").read_text(encoding="utf-8")
        self.assertEqual(source.count("python -m unittest discover -s tools/engineering"), 1)

    def test_active_documents_do_not_reintroduce_static_checkpoint(self):
        for relative in ("AGENTS.md", "docs/engineering/DEVELOPMENT_REGULATION.md"):
            text = (ROOT / relative).read_text(encoding="utf-8")
            with self.subTest(path=relative):
                self.assertNotIn("Draft PR193", text)
                self.assertNotIn("АКТУАЛЬНЫЙ CHECKPOINT", text)
        handoff = (ROOT / "docs/engineering/LEAD_MASTER_HANDOFF.md").read_text(encoding="utf-8")
        self.assertIn("ИСТОРИЧЕСКИЙ", handoff[:1200])
        self.assertNotIn("АКТУАЛЬНЫЙ CHECKPOINT", handoff)
        self.assertNotIn("## Открытые поручения (приоритет)", handoff)
        roadmap = (ROOT / "ROADMAP.md").read_text(encoding="utf-8")
        self.assertNotIn("## Текущая очередь разработки", roadmap)
        state = (ROOT / "docs/engineering/STATE_SOURCE.md").read_text(encoding="utf-8")
        self.assertIn("GitHub is the only authoritative source", state)
        self.assertIsNone(re.search(r"\b[0-9a-f]{40}\b", state))

    def test_strict_dod_is_limited_to_release_and_security(self):
        template = (ROOT / ".github/PULL_REQUEST_TEMPLATE.md").read_text(encoding="utf-8")
        regulation = (ROOT / "docs/engineering/DEVELOPMENT_REGULATION.md").read_text(encoding="utf-8")
        self.assertIn("Release / security only", template)
        self.assertIn("Lightweight", template)
        self.assertRegex(regulation, r"(?i)lightweight")
        self.assertRegex(regulation, r"(?i)release.*security|security.*release")


if __name__ == "__main__":
    unittest.main()
