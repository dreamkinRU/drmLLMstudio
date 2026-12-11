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
