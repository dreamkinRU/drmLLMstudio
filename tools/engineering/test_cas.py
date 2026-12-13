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


    def test_link_rejected(self):
        with tempfile.TemporaryDirectory() as root:
            store=BlobStore(Path(root)/"cas")
            key=store.put(b"hello")
            target=Path(root)/"target"
            target.write_bytes(b"hello")
            path=store.root/key
            path.unlink()
            try:
                path.symlink_to(target)
            except OSError as exc:
                self.skipTest("symlink unavailable: "+str(exc))
            with self.assertRaises(ValueError):
                store.get(key)
