import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from snapshot_manifest import capture

class SnapshotTests(unittest.TestCase):
    @patch("snapshot_manifest.collect",return_value={"manifest":{"schema":1},"fingerprint":"test"})
    def test_capture(self,_):
        with tempfile.TemporaryDirectory() as d:
            def git(*args):
                subprocess.run(["git","-C",d,*args],check=True,capture_output=True)
            git("init")
            git("-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","initial")
            self.assertEqual(capture(d),capture(d))
            (Path(d)/"untracked.txt").write_text("dirty")
            with self.assertRaises(ValueError):
                capture(d)
