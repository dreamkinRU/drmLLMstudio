"""D2-31: read-only manifest SHA256 verification for Portable artifacts."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from contextlib import redirect_stdout
from io import StringIO

from portable_manifest_verify import load_manifest, main, verify_manifest


def sha(data):
    return hashlib.sha256(data).hexdigest()


class TestPortableManifestVerify(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def write(self, name, data):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)

    def manifest(self, files):
        return {"files": files}

    def test_matching_exe_worker_readme_pass(self):
        self.write("drmLLMstudio.exe", b"exe")
        self.write("worker/drm-worker.exe", b"worker")
        self.write("README.md", b"readme")
        m = self.manifest([
            {"path": "drmLLMstudio.exe", "sha256": sha(b"exe")},
            {"path": "worker/drm-worker.exe", "sha256": sha(b"worker")},
            {"path": "README.md", "sha256": sha(b"readme")},
        ])
        self.assertEqual(verify_manifest(self.root, m), [])

    def test_hash_mismatch_detected(self):
        self.write("drmLLMstudio.exe", b"exe")
        m = self.manifest([{"path": "drmLLMstudio.exe", "sha256": sha(b"other")}])
        problems = verify_manifest(self.root, m)
        self.assertEqual(len(problems), 1)
        self.assertIn("hash mismatch", problems[0][1])

    def test_missing_file_detected(self):
        m = self.manifest([{"path": "worker.exe", "sha256": sha(b"x")}])
        self.assertEqual(verify_manifest(self.root, m), [("worker.exe", "missing file")])

    def test_path_traversal_and_absolute_rejected(self):
        self.write("outside.txt", b"x")
        for bad in ("../outside.txt", "/etc/passwd", "..\\win.txt", "a/../../b"):
            with self.subTest(path=bad):
                m = self.manifest([{"path": bad, "sha256": sha(b"x")}])
                self.assertEqual(verify_manifest(self.root, m), [(bad, "unsafe path")])

    def test_duplicate_and_invalid_sha_rejected(self):
        self.write("a.bin", b"a")
        m = self.manifest([
            {"path": "a.bin", "sha256": sha(b"a")},
            {"path": "a.bin", "sha256": sha(b"a")},
            {"path": "b.bin", "sha256": "xyz"},
        ])
        problems = verify_manifest(self.root, m)
        self.assertEqual([p[1] for p in problems], ["duplicate entry", "invalid sha256"])

    def test_load_manifest_requires_files_list(self):
        path = self.root / "m.json"
        path.write_text(json.dumps({"nope": 1}), encoding="utf-8")
        with self.assertRaises(ValueError):
            load_manifest(path)

    def test_cli_exit_codes(self):
        self.write("app.exe", b"exe")
        mpath = self.root / "manifest.json"
        mpath.write_text(json.dumps(self.manifest(
            [{"path": "app.exe", "sha256": sha(b"exe")}])), encoding="utf-8")
        with redirect_stdout(StringIO()):
            self.assertEqual(main([str(self.root), str(mpath)]), 0)
        mpath.write_text(json.dumps(self.manifest(
            [{"path": "app.exe", "sha256": sha(b"bad")}])), encoding="utf-8")
        out = StringIO()
        with redirect_stdout(out):
            self.assertEqual(main([str(self.root), str(mpath)]), 1)
        self.assertIn("hash mismatch", out.getvalue())


if __name__ == "__main__":
    unittest.main()
