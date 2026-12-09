import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from environment_fingerprint import collect,digest

class FingerprintTests(unittest.TestCase):
    def test_order(self):
        self.assertEqual(digest({"a":1,"b":2}),digest({"b":2,"a":1}))

    @patch("environment_fingerprint.version",return_value="test")
    def test_lock_change(self,_):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"Cargo.lock"
            p.write_text("a")
            a=collect(d)
            self.assertEqual(a,collect(d))
            p.write_text("b")
            self.assertNotEqual(a["fingerprint"],collect(d)["fingerprint"])
