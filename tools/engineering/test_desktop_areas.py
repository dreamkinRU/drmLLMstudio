"""Contract tests for the standalone Desktop path-area reporter."""

import json
import subprocess
import sys
import unittest
from pathlib import Path

from desktop_areas import classify

SCRIPT = Path(__file__).with_name("desktop_areas.py")


class DesktopAreasTests(unittest.TestCase):
    def run_cli(self, text: str) -> dict:
        result = subprocess.run(
            [sys.executable, str(SCRIPT)],
            input=text,
            text=True,
            capture_output=True,
            check=True,
        )
        self.assertEqual(result.stderr, "")
        return json.loads(result.stdout)

    def test_all_known_areas_sorted(self):
        self.assertEqual(
            self.run_cli(
                "packages/visual/skin/engine.mjs\n"
                "apps/desktop/src/visual/hardware.tsx\n"
                "apps/desktop/src/models/plan.ts\n"
                "apps/desktop/src/chat/Reply.tsx\n"
                "apps/desktop/src/platform/preferences.ts\n"
            ),
            {"areas": ["chat", "models", "platform", "skin", "visual"], "full": False},
        )

    def test_duplicate_paths_and_areas(self):
        self.assertEqual(
            self.run_cli("apps/desktop/src/chat/a.ts\napps/desktop/src/chat/a.ts\napps/desktop/src/chat/b.ts\n"),
            {"areas": ["chat"], "full": False},
        )

    def test_mixed_known_and_unknown(self):
        self.assertEqual(
            self.run_cli("apps/desktop/src/models/plan.ts\nREADME.md\n"),
            {"areas": ["models"], "full": True},
        )

    def test_empty_input(self):
        self.assertEqual(self.run_cli(""), {"areas": [], "full": True})

    def test_unmatched_and_main(self):
        for path in (
            "apps/desktop/src/main.tsx",
            "apps/desktop/src/chatPresentation.ts",
            "apps/desktop/src/chat",
            "packages/visual/themes/base.drmskin",
            "other/main.tsx",
        ):
            with self.subTest(path=path):
                self.assertEqual(classify([path]), {"areas": [], "full": True})

    def test_traversal_and_noncanonical_paths(self):
        for path in (
            "apps/desktop/src/chat/../models/plan.ts",
            "../apps/desktop/src/chat/a.ts",
            "/apps/desktop/src/chat/a.ts",
            "apps//desktop/src/chat/a.ts",
            "apps/desktop/src/chat/./a.ts",
            "apps\\desktop\\src\\chat\\a.ts",
            "",
        ):
            with self.subTest(path=path):
                self.assertTrue(classify([path])["full"])

    def test_blank_line_in_mixed_input_requires_full(self):
        self.assertEqual(
            self.run_cli("apps/desktop/src/platform/updates.ts\n\n"),
            {"areas": ["platform"], "full": True},
        )


if __name__ == "__main__":
    unittest.main()
