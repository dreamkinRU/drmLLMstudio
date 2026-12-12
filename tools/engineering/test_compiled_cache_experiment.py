import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from compiled_cache_experiment import plan, validate_artifact

class CrossRevisionProtocolTests(unittest.TestCase):
    def setUp(self):
        self.a = {"schema": 1, "mode": "cpu", "source_sha": "a" * 40,
                  "compatibility_sha256": "c" * 64, "cache_authorized": False}
        self.b = dict(self.a, source_sha="b" * 40)

    def test_equal_fingerprint_only_permits_observation(self):
        p = plan(self.a, self.b)
        self.assertEqual(p["status"], "COMPATIBLE_INPUTS_ONLY")
        self.assertFalse(p["artifact_restore_allowed"])
        self.assertTrue(p["tests_must_run"])

    def test_other_commit_required(self):
        with self.assertRaises(ValueError):
            plan(self.a, self.a)

    def test_changed_fingerprint_blocks_comparison(self):
        p = plan(self.a, dict(self.b, compatibility_sha256="d" * 64))
        self.assertEqual(p["status"], "NOT_COMPARABLE")
        self.assertFalse(p["artifact_restore_allowed"])

    def test_backend_mismatch_blocks(self):
        with self.assertRaisesRegex(ValueError, "backend mismatch"):
            plan(self.a, dict(self.b, mode="vulkan"))

    def test_malformed_and_trust_claims_block(self):
        for changed in (dict(self.b, cache_authorized=True),
                        dict(self.b, extra=True),
                        dict(self.b, source_sha="../unsafe")):
            with self.assertRaises(ValueError):
                plan(self.a, changed)

    def test_integrity_alone_never_authorizes_restore(self):
        import hashlib
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "native-target.zip"
            path.write_bytes(b"sample")
            manifest = {"schema": 1, "source_sha": "a" * 40, "mode": "cpu",
                        "artifact_sha256": hashlib.sha256(b"sample").hexdigest(),
                        "target_relative_path": "quarantine/native-target.zip",
                        "trusted_build": False, "tests_passed": False}
            result = validate_artifact(manifest, path, expected_source_sha="a" * 40,
                                       expected_mode="cpu")
            self.assertTrue(result["integrity_checked"])
            self.assertFalse(result["restore_authorized"])
            self.assertFalse(result["execution_authorized"])
            path.write_bytes(b"tampered")
            with self.assertRaisesRegex(ValueError, "SHA256 mismatch"):
                validate_artifact(manifest, path, expected_source_sha="a" * 40,
                                  expected_mode="cpu")

    def test_artifact_trust_assertion_blocks(self):
        import hashlib
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "native-target.zip"
            path.write_bytes(b"sample")
            manifest = {"schema": 1, "source_sha": "a" * 40, "mode": "cpu",
                        "artifact_sha256": hashlib.sha256(b"sample").hexdigest(),
                        "target_relative_path": "quarantine/native-target.zip",
                        "trusted_build": True, "tests_passed": False}
            with self.assertRaisesRegex(ValueError, "trust"):
                validate_artifact(manifest, path, expected_source_sha="a" * 40,
                                  expected_mode="cpu")
