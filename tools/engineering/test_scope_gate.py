import tempfile
import unittest
from pathlib import Path

from scope_gate import CheckFailure, classify_paths, validate_markdown_links


class ScopeGateTests(unittest.TestCase):
    def test_docs_only_is_lightweight(self):
        result = classify_paths(["README.md", "docs/engineering/DEVELOPMENT_REGULATION.md"], set(), "pull_request")
        self.assertFalse(result["full"])
        self.assertEqual(result["class"], "docs")
        self.assertEqual(result["dod"], "lite")

    def test_small_label_is_lightweight_for_ordinary_frontend(self):
        result = classify_paths(["apps/desktop/src/hook.ts"], {"small"}, "pull_request")
        self.assertFalse(result["full"])
        self.assertEqual(result["class"], "small")

    def test_small_label_cannot_bypass_sensitive_paths(self):
        for path in ("crates/drm-runtime/src/lib.rs", ".github/workflows/core-candidate.yml", "tools/engineering/scope_gate.py", "apps/desktop/src-tauri/tauri.conf.json"):
            with self.subTest(path=path):
                result = classify_paths([path], {"small"}, "pull_request")
                self.assertTrue(result["full"])
        self.assertEqual(classify_paths(["apps/desktop/src-tauri/tauri.conf.json"], {"small"}, "pull_request")["dod"], "strict")

    def test_security_and_release_docs_keep_strict_dod(self):
        for path in ("docs/quality/ACCEPTANCE.md", "docs/releases/v0.1.19.md"):
            with self.subTest(path=path):
                result = classify_paths([path], set(), "pull_request")
                self.assertFalse(result["full"])
                self.assertEqual(result["dod"], "strict")

    def test_mixed_docs_and_code_requires_full_without_label(self):
        result = classify_paths(["README.md", "apps/desktop/src/hook.ts"], set(), "pull_request")
        self.assertTrue(result["full"])

    def test_theme_only_skips_native_but_preserves_browser_route(self):
        for paths in (
            ["apps/desktop/src/style.css"],
            ["README.md", "apps/desktop/src/style.css"],
        ):
            with self.subTest(paths=paths):
                result = classify_paths(paths, set(), "pull_request")
                self.assertTrue(result["full"])
                self.assertFalse(result["native"])
                self.assertEqual(result["reason"], "theme-browser-only")

    def test_theme_filter_fails_closed_for_sensitive_and_mixed_code(self):
        for paths in (
            [".github/workflows/style.css"],
            ["docs/releases/v0.1.34.md", "apps/desktop/src/style.css"],
        ):
            with self.subTest(paths=paths):
                result = classify_paths(paths, {"small"}, "pull_request")
                self.assertTrue(result["full"])
                self.assertTrue(result["native"])
        mixed = classify_paths(["apps/desktop/src/style.css", "apps/desktop/src/hook.ts"], set(), "pull_request")
        self.assertTrue(mixed["full"])
        self.assertTrue(mixed["native"])

    def test_unknown_diff_fails_closed(self):
        result = classify_paths(None, {"small"}, "pull_request")
        self.assertTrue(result["full"])
        self.assertTrue(result["native"])
        self.assertEqual(result["reason"], "unknown-diff")

    def test_manual_dispatch_is_full(self):
        result = classify_paths([], {"small"}, "workflow_dispatch")
        self.assertTrue(result["full"])
        self.assertEqual(result["reason"], "manual")

    def test_markdown_links_are_checked(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            document = root / "docs" / "example.md"
            document.parent.mkdir()
            document.write_text("[ok](other.md) [external](https://example.com)", encoding="utf-8")
            (root / "docs" / "other.md").write_text("ok", encoding="utf-8")
            validate_markdown_links(document, root)
            document.write_text("[broken](missing.md)", encoding="utf-8")
            with self.assertRaises(CheckFailure):
                validate_markdown_links(document, root)


if __name__ == "__main__":
    unittest.main()
