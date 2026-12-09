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

    @patch("environment_fingerprint.version",return_value="test")
    def test_declared_inputs(self,_):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            (root/"nested").mkdir()
            p=root/"nested"/"Cargo.lock"
            p.write_text("a")
            inputs=["nested/Cargo.lock"]
            a=collect(root,required_inputs=inputs,build_profile="debug")
            self.assertNotEqual(a["fingerprint"],collect(root,required_inputs=inputs,build_profile="release")["fingerprint"])
            p.write_text("b")
            self.assertNotEqual(a["fingerprint"],collect(root,required_inputs=inputs,build_profile="debug")["fingerprint"])
            for name in ("../outside","missing","nested/../Cargo.lock","/absolute"):
                with self.subTest(name=name),self.assertRaises(ValueError):
                    collect(root,required_inputs=[name])
            link=root/"link"
            try:
                link.symlink_to(root/"nested",target_is_directory=True)
            except OSError:
                return
            with self.assertRaises(ValueError):
                collect(root,required_inputs=["link/Cargo.lock"])
