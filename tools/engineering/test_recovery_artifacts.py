import tempfile
import unittest
from pathlib import Path
from recovery_artifacts import manifest, verify

class ArtifactTests(unittest.TestCase):
    def test_modified_missing_and_added_files(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            p=root/"result"
            p.write_bytes(b"original")
            expected=manifest(root)
            self.assertTrue(verify(root,expected))
            p.write_bytes(b"changed")
            self.assertFalse(verify(root,expected))
            p.write_bytes(b"original")
            (root/"extra").touch()
            self.assertFalse(verify(root,expected))
            (root/"extra").unlink()
            p.unlink()
            self.assertFalse(verify(root,expected))
    def test_empty_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaises(ValueError):
                manifest(d)


class RootJunctionTests(unittest.TestCase):
    def test_root_junction_rejected(self):
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            (root/"file").write_text("data")
            with patch.object(type(root),"is_junction",return_value=True,create=True):
                with self.assertRaisesRegex(ValueError,"invalid artifact root"):
                    manifest(root)


    @unittest.skipUnless(__import__("os").name=="nt","Windows junction integration")
    def test_real_windows_junction(self):
        import subprocess
        import os
        with tempfile.TemporaryDirectory() as d:
            base=Path(d)
            target=base/"target"
            target.mkdir()
            (target/"file").write_text("data")
            link=base/"junction"
            subprocess.run(["cmd.exe","/d","/c","mklink","/J",str(link),str(target)],check=True,capture_output=True)
            try:
                self.assertTrue(link.is_junction())
                with self.assertRaisesRegex(ValueError,"invalid artifact root"):
                    manifest(link)
                with self.assertRaisesRegex(ValueError,"artifact links"):
                    manifest(base)
            finally:
                os.rmdir(link)
