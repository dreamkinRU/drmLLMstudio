import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from collect_cache_identity import require_clean, tree_hash

class CollectorTests(unittest.TestCase):
    def test_clean(self):
        with patch("collect_cache_identity.run", return_value=""):
            require_clean(Path("."))

    def test_dirty_is_not_ignored(self):
        with patch("collect_cache_identity.run", return_value="?? unexpected.py"):
            with self.assertRaisesRegex(ValueError, "unexpected.py"):
                require_clean(Path("."))

    def test_content_changes_digest(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            p = root / "input"
            p.write_bytes(b"a")
            a = tree_hash(root)
            p.write_bytes(b"b")
            self.assertNotEqual(a, tree_hash(root))

    def test_parallel_hash_matches_serial(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for i in range(17):
                (root / str(i)).write_bytes(bytes([i]) * 4096)
            self.assertEqual(tree_hash(root), tree_hash(root, workers=4))

    def test_sdk_ab_order_and_digest(self):
        from collect_cache_identity import sdk_ab
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "header.h").write_bytes(b"header")
            expected, samples = sdk_ab(root)
            self.assertEqual(expected, tree_hash(root))
            self.assertEqual([x["workers"] for x in samples], [1, 4, 4, 1])
            self.assertTrue(all(x["seconds"] >= 0 for x in samples))

    def test_instrumentation_scope(self):
        from collect_cache_identity import instrumentation_path
        self.assertTrue(instrumentation_path("tools/engineering/collect_cache_identity.py"))
        self.assertTrue(instrumentation_path(".github/workflows/engineering-cache-observe.yml"))
        self.assertFalse(instrumentation_path("tools/llama-native/build.rs"))
        self.assertFalse(instrumentation_path(".github/ci/environment.json"))

    def test_reverse_ab(self):
        from collect_cache_identity import sdk_ab
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "header.h").write_bytes(b"header")
            expected, samples = sdk_ab(root, reverse=True)
            self.assertEqual(expected, tree_hash(root))
            self.assertEqual([x["workers"] for x in samples], [4, 1, 1, 4])
