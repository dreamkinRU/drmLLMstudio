from __future__ import annotations

import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from tools.engineering import check_release_ready


class ReleaseReadyTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary.name)
        self.config = self.root / "apps/desktop/src-tauri/tauri.conf.json"
        self.config.parent.mkdir(parents=True)
        self.config.write_text(json.dumps({"version": "1.2.3"}), encoding="utf-8")
        self.notes = self.root / "docs/releases/v1.2.3.md"
        self.notes.parent.mkdir(parents=True)
        self.notes.write_text("# Release 1.2.3\n", encoding="utf-8")
        (self.root / "app.exe").write_bytes(b"application")
        (self.root / "worker.exe").write_bytes(b"worker")
        (self.root / "drmSkinStudio.zip").write_bytes(b"skin")
        self._write_manifest()
        self._write_skin()

    def tearDown(self):
        self.temporary.cleanup()

    def _sha(self, name: str) -> str:
        return hashlib.sha256((self.root / name).read_bytes()).hexdigest()

    def _write_manifest(self, lines: list[str] | None = None):
        if lines is None:
            lines = [f"{self._sha('app.exe')}  app.exe", f"{self._sha('worker.exe')}  worker.exe"]
        (self.root / "SHA256SUMS.txt").write_text("\n".join(lines) + "\n", encoding="ascii")

    def _write_skin(self, digest: str | None = None):
        value = digest or self._sha("drmSkinStudio.zip")
        (self.root / "drmSkinStudio.zip.sha256").write_text(
            f"{value}  drmSkinStudio.zip\n", encoding="ascii"
        )

    def test_ready_report_verifies_and_derives_publish_inventory(self):
        report = check_release_ready.evaluate(self.root)
        self.assertEqual(report["schema"], "drm.release-ready.v1")
        self.assertEqual(report["status"], "READY")
        self.assertEqual(report["tag"], "v1.2.3")
        self.assertEqual(
            report["publishAssets"],
            [
                "app.exe",
                "worker.exe",
                "SHA256SUMS.txt",
                "drmSkinStudio.zip",
                "drmSkinStudio.zip.sha256",
            ],
        )

    def test_cli_writes_report_to_regular_directory(self):
        output = self.root / "release-ready.json"
        result = check_release_ready.main(["--root", str(self.root), "--output", str(output)])
        self.assertEqual(result, 0)
        self.assertEqual(json.loads(output.read_text(encoding="utf-8"))["status"], "READY")

    def test_hold_marker_fails(self):
        self.notes.write_text("# Notes\n<!-- stable-publish: hold -->\n", encoding="utf-8")
        with self.assertRaisesRegex(check_release_ready.ReleaseReadyError, "held"):
            check_release_ready.evaluate(self.root)

    def test_version_notes_mismatch_fails(self):
        other = self.root / "docs/releases/v1.2.4.md"
        other.write_text("# Wrong\n", encoding="utf-8")
        with self.assertRaisesRegex(check_release_ready.ReleaseReadyError, "mismatch"):
            check_release_ready.evaluate(self.root, notes="docs/releases/v1.2.4.md")

    def test_missing_notes_fail(self):
        self.notes.unlink()
        with self.assertRaisesRegex(check_release_ready.ReleaseReadyError, "Release notes"):
            check_release_ready.evaluate(self.root)

    def test_asset_hash_mismatch_fails(self):
        (self.root / "app.exe").write_bytes(b"tampered")
        with self.assertRaisesRegex(check_release_ready.ReleaseReadyError, "app.exe"):
            check_release_ready.evaluate(self.root)

    def test_duplicate_manifest_asset_fails_case_insensitively(self):
        digest = self._sha("app.exe")
        self._write_manifest([f"{digest}  app.exe", f"{digest}  APP.EXE"])
        with self.assertRaisesRegex(check_release_ready.ReleaseReadyError, "Duplicate"):
            check_release_ready.evaluate(self.root)

    def test_unsafe_manifest_name_fails(self):
        digest = self._sha("app.exe")
        self._write_manifest([f"{digest}  ../app.exe"])
        with self.assertRaisesRegex(check_release_ready.ReleaseReadyError, "Unsafe"):
            check_release_ready.evaluate(self.root)

    def test_skin_checksum_failure_fails(self):
        self._write_skin("0" * 64)
        with self.assertRaisesRegex(check_release_ready.ReleaseReadyError, "Skin archive"):
            check_release_ready.evaluate(self.root)

    def test_output_symlink_is_rejected(self):
        target = self.root / "target.json"
        output = self.root / "output.json"
        output.symlink_to(target)
        result = check_release_ready.main(["--root", str(self.root), "--output", str(output)])
        self.assertEqual(result, 1)
        self.assertFalse(target.exists())

    def test_publish_workflow_uses_gate_before_create(self):
        workflow = (
            Path(__file__).resolve().parents[2] / ".github/workflows/desktop-candidate.yml"
        ).read_text(encoding="utf-8")
        publish = workflow.split("  publish:\n", 1)[1].split("  modular_package:\n", 1)[0]
        self.assertIn("check_release_ready.py", publish)
        self.assertIn('"${assets[@]}"', publish)
        self.assertLess(publish.index("check_release_ready.py"), publish.index("gh release create"))
        self.assertNotIn("using default notes", publish)
        self.assertNotIn("Stable $tag publish held", publish)


if __name__ == "__main__":
    unittest.main()
