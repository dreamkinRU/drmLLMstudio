import tempfile
import unittest
from pathlib import Path
from package_comparison import compare

class PackageComparisonTests(unittest.TestCase):
    def test_only_changed_module_downloaded(self):
        with tempfile.TemporaryDirectory() as d:
            old, new = Path(d)/"old", Path(d)/"new"
            old.mkdir()
            new.mkdir()
            for p in (old, new):
                (p/"vulkan.dll").write_bytes(b"unchanged")
            (old/"host.exe").write_bytes(b"old")
            (new/"host.exe").write_bytes(b"new!")
            (old/"obsolete.dll").write_bytes(b"obsolete")
            result = compare(old, new)
            self.assertEqual(result["download_bytes"], 4)
            self.assertEqual(result["removed"], ["obsolete.dll"])
            self.assertEqual(len(result["changed"]), 1)
