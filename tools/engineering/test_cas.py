import tempfile
import unittest
from pathlib import Path
from cas import BlobStore

class CasTests(unittest.TestCase):
    def test_integrity(self):
        with tempfile.TemporaryDirectory() as root:
            store = BlobStore(root)
            key = store.put(b"hello")
            self.assertEqual(store.put(b"hello"), key)
            self.assertEqual(store.get(key), b"hello")
            (Path(root) / key).write_bytes(b"bad")
            with self.assertRaises(ValueError):
                store.get(key)
            with self.assertRaises(ValueError):
                store.get("../escape")
