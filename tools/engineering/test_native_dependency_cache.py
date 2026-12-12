import tempfile
import unittest
from pathlib import Path
from native_dependency_cache import (cargo_command, differential, quarantine,
                                     validate_bundle)
from compiled_cache_transport import make_archive, provenance

class NativeDependencyTests(unittest.TestCase):
    def setUp(self):
        self.sha = "a" * 40

    def test_features_separated(self):
        self.assertIn("test", cargo_command("cpu"))
        self.assertIn("--features", cargo_command("vulkan"))
        self.assertNotIn("--features", cargo_command("cpu"))
        with self.assertRaises(ValueError):
            cargo_command("bad")

    def test_differential_fails_closed(self):
        cpu = {"test_counts": [2, 0]}
        self.assertFalse(differential("cpu", cpu, cpu)["cache_authorized"])
        with self.assertRaisesRegex(ValueError, "coverage"):
            differential("cpu", cpu, {"test_counts": [1, 0]})
        vk = {"binary_sha256": "a" * 64}
        self.assertFalse(differential("vulkan", vk, vk)["cross_revision_reuse_proven"])
        with self.assertRaisesRegex(ValueError, "SHA256"):
            differential("vulkan", vk, {"binary_sha256": "b" * 64})

    def test_quarantine_only_roundtrip(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            lib = root / "target/release/build/llama-cpp-sys-2-1/out/lib/llama.lib"
            lib.parent.mkdir(parents=True)
            lib.write_bytes(b"native")
            result = quarantine(root / "target", root / "quarantine", "cpu",
                                self.sha, "1234")
            self.assertEqual(result["verified_files"], 1)
            self.assertFalse(result["restore_authorized"])
            self.assertFalse(result["production_restore_authorized"])
            self.assertFalse(result["provenance_trusted"])
            self.assertEqual((root / "quarantine/inspected-not-executable/"
                              "release/build/llama-cpp-sys-2-1/out/lib/llama.lib"
                              ).read_bytes(), b"native")

    def test_no_native_outputs_blocks(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "target/release").mkdir(parents=True)
            with self.assertRaisesRegex(ValueError, "no safe"):
                quarantine(root / "target", root / "quarantine", "cpu",
                           self.sha, "1234")

    def test_replay_backend_tampering_blocked(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "src").mkdir()
            (root / "src/one.lib").write_bytes(b"safe")
            zip_path = root / "data.zip"
            manifest = make_archive(root / "src", zip_path, self.sha, "cpu")
            record = provenance(self.sha, manifest["artifact_sha256"], "7", "source")
            self.assertFalse(validate_bundle(manifest, record, zip_path, "cpu",
                                             self.sha, "7")["restore_authorized"])
            with self.assertRaisesRegex(ValueError, "provenance"):
                validate_bundle(manifest, record, zip_path, "cpu", self.sha, "8")
            with self.assertRaisesRegex(ValueError, "backend"):
                validate_bundle(manifest, record, zip_path, "vulkan", self.sha, "7")
            with zip_path.open("ab") as output:
                output.write(b"tamper")
            with self.assertRaisesRegex(ValueError, "SHA256"):
                validate_bundle(manifest, record, zip_path, "cpu", self.sha, "7")
