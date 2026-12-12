import json
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path
from compiled_cache_transport import make_archive, observe, inspect_archive, provenance, verify_provenance

class TransportTests(unittest.TestCase):
    def setUp(self):
        self.s = "a" * 40

    def prepare(self, root):
        target = root / "target"
        target.mkdir()
        (target / "lib.rlib").write_bytes(b"compiled bytes")
        archive = root / "quarantine/native-target.zip"
        manifest = make_archive(target, archive, self.s, "cpu")
        path = root / "manifest.json"
        path.write_text(json.dumps(manifest), encoding="utf-8")
        return archive, path

    def test_roundtrip_observation_never_restores(self):
        with tempfile.TemporaryDirectory() as d:
            archive, manifest = self.prepare(Path(d))
            result = observe(manifest, archive, self.s, "cpu")
            self.assertEqual(result["status"], "INTEGRITY_ONLY_NO_RESTORE")
            self.assertFalse(result["execution_authorized"])
            self.assertFalse(result["restore_authorized"])
            self.assertTrue(result["tests_must_run"])
            self.assertEqual(result["archive"]["files"], 1)

    def test_modified_archive_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            archive, manifest = self.prepare(Path(d))
            with archive.open("ab") as out:
                out.write(b"tampered")
            with self.assertRaisesRegex(ValueError, "SHA256 mismatch"):
                observe(manifest, archive, self.s, "cpu")

    def test_wrong_source_and_backend_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            archive, manifest = self.prepare(Path(d))
            with self.assertRaises(ValueError):
                observe(manifest, archive, "b" * 40, "cpu")
            with self.assertRaises(ValueError):
                observe(manifest, archive, self.s, "vulkan")

    def test_traversal_member_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "data.zip"
            with zipfile.ZipFile(path, "w") as archive:
                archive.writestr("../outside", "bad")
            with self.assertRaisesRegex(ValueError, "unsafe"):
                inspect_archive(path)

    def test_duplicate_member_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "data.zip"
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                with zipfile.ZipFile(path, "w") as archive:
                    archive.writestr("x", "first")
                    archive.writestr("x", "second")
            with self.assertRaisesRegex(ValueError, "unsafe"):
                inspect_archive(path)

    def test_size_cap_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "data.zip"
            with zipfile.ZipFile(path, "w") as archive:
                archive.writestr("large", b"12345")
            with self.assertRaisesRegex(ValueError, "size"):
                inspect_archive(path, max_bytes=2)

    def test_empty_target_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            target = root / "target"
            target.mkdir()
            with self.assertRaisesRegex(ValueError, "empty"):
                make_archive(target, root / "out.zip", self.s, "cpu")

    def test_same_run_provenance_and_replay_rejection(self):
        sha, digest = "a" * 40, "b" * 64
        manifest = {"artifact_sha256": digest}
        record = provenance(sha, digest, "123", "source")
        self.assertFalse(verify_provenance(record, manifest, run_id="123",
                                          source_sha=sha)["provenance_trusted"])
        with self.assertRaisesRegex(ValueError, "provenance mismatch"):
            verify_provenance(record, manifest, run_id="124", source_sha=sha)
        with self.assertRaisesRegex(ValueError, "invalid producer"):
            provenance(sha, digest, "123", "consumer")
