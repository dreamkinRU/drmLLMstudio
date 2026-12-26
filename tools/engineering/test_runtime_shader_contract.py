"""Negative/positive integrity-only cases; no Rust, Vulkan SDK or GPU required."""
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch

from runtime_shader_contract import (
    RUNTIME, SOURCE_FILES, TOOLCHAIN, make_candidate, plan, source_identity,
    verify_candidate, verify_release, _atomic_json,
)


class ContractTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.source = self.root / "studio"
        self.assets = self.root / "runtime"
        self.source.mkdir()
        self.assets.mkdir()
        self.sha = "a" * 40
        for name in SOURCE_FILES:
            p = self.source / name
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes((name + " test input").encode())
        for name in RUNTIME:
            data = b"DRMSPK01" + struct.pack("<I", 1) if name == "drm-shaders.pack" else (name + " binary").encode()
            (self.assets / name).write_bytes(data)

    def receipt(self):
        return make_candidate(self.source, self.sha, self.assets)

    def test_roundtrip(self):
        r = self.receipt()
        self.assertEqual(len(r["assets"]), 8)
        self.assertEqual(r["status"], "CANDIDATE_UNVERIFIED")
        verify_candidate(r, self.assets, self.source)
        self.assertEqual(plan(self.source, self.sha)["status"], "PLAN_ONLY_NOT_RUN")

    def test_reject_tamper(self):
        r = self.receipt()
        (self.assets / "ggml-vulkan.dll").write_bytes(b"corrupt")
        with self.assertRaisesRegex(ValueError, "bytes differ"):
            verify_candidate(r, self.assets)

    def test_reject_missing_extra_and_case_mismatch(self):
        r = self.receipt()
        (self.assets / "extra.txt").write_text("hello")
        with self.assertRaises(ValueError):
            verify_candidate(r, self.assets)
        (self.assets / "extra.txt").unlink()
        p = self.assets / "llama.dll"
        p.rename(self.assets / "LLAMA.dll")
        with self.assertRaises(ValueError):
            verify_candidate(r, self.assets)
        (self.assets / "LLAMA.dll").rename(p)
        p.unlink()
        with self.assertRaises(ValueError):
            verify_candidate(r, self.assets)

    def test_reject_symlink(self):
        (self.assets / "llama.dll").unlink()
        try:
            (self.assets / "llama.dll").symlink_to(self.assets / "ggml.dll")
        except OSError as error:
            self.skipTest(f"Symlinks unavailable on this runner: {error}")
        with self.assertRaisesRegex(ValueError, "non-symlink"):
            self.receipt()

    def test_source_sha_and_digest(self):
        with self.assertRaises(ValueError):
            source_identity(self.source, "bad")
        r = self.receipt()
        (self.source / SOURCE_FILES[0]).write_text("changed")
        with self.assertRaisesRegex(ValueError, "Source fingerprint changed"):
            verify_candidate(r, self.assets, self.source)

    def test_reject_wrong_toolchain_and_source_provenance(self):
        r = self.receipt()
        r["identity"]["toolchain"] = {**TOOLCHAIN, "rust": "nightly"}
        with self.assertRaisesRegex(ValueError, "toolchain"):
            verify_candidate(r, self.assets)
        r = self.receipt()
        r["status"] = "SOURCE_BUILT_VERIFIED"
        with self.assertRaisesRegex(ValueError, "trusted"):
            verify_candidate(r, self.assets)

    def test_reject_forged_hashes(self):
        r = self.receipt()
        r["assets"]["ggml.dll"]["sha256"] = "f" * 64
        with self.assertRaisesRegex(ValueError, "group digest"):
            verify_candidate(r, self.assets)
        r = self.receipt()
        r["assets"]["ggml.dll"]["bytes"] = True
        with self.assertRaisesRegex(ValueError, "digest entry"):
            verify_candidate(r, self.assets)

    def test_budget_and_shader_header(self):
        with patch("runtime_shader_contract.BUDGET", 10):
            with self.assertRaisesRegex(ValueError, "budget exceeded"):
                self.receipt()
        (self.assets / "drm-shaders.pack").write_bytes(b"BROKEN")
        with self.assertRaisesRegex(ValueError, "header"):
            self.receipt()

    def test_atomic_json_and_reject_linked_destination(self):
        out = self.root / "result.json"
        _atomic_json(out, self.receipt())
        self.assertEqual(json.loads(out.read_text())["status"], "CANDIDATE_UNVERIFIED")
        out.unlink()
        out.symlink_to(self.source / SOURCE_FILES[0])
        with self.assertRaisesRegex(ValueError, "symlink"):
            _atomic_json(out, self.receipt())

    def test_verify_release_manifest(self):
        import hashlib
        sums = self.root / "SHA256SUMS.txt"
        lines = []
        for name in RUNTIME:
            digest = hashlib.sha256((self.assets / name).read_bytes()).hexdigest()
            lines.append(f"{digest}  {name}")
        sums.write_text("\n".join(lines) + "\n")
        matched = verify_release(self.assets, sums)
        self.assertEqual(set(matched), set(RUNTIME))
        (self.assets / "ggml.dll").write_bytes(b"tampered")
        with self.assertRaisesRegex(ValueError, "mismatch"):
            verify_release(self.assets, sums)


if __name__ == "__main__":
    unittest.main()
