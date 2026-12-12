import hashlib
import tempfile
import unittest
from pathlib import Path
from verify_components import verify_component


class VerificationTests(unittest.TestCase):
    def test_digest_and_tampering(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "worker"
            path.write_bytes(b"trusted")
            digest = hashlib.sha256(b"trusted").hexdigest()
            verify_component(path, digest)
            path.write_bytes(b"changed")
            with self.assertRaises(ValueError):
                verify_component(path, digest)
            with self.assertRaises(ValueError):
                verify_component(path, "invalid")
