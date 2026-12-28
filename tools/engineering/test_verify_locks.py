import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import tempfile
import tarfile
import unittest

from verify_locks import VerificationError, main, verify


class VerifyLocksTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.vendor = self.root / "vendor"
        self.crates = self.root / "crates"
        self.vendor.mkdir()
        self.crates.mkdir()
        self.lock = self.root / "Cargo.lock"
        self.packages = []

    def add_package(self, name, version, files=None, archive=None, unversioned=False):
        files = files or {
            "Cargo.toml": f"[package]\nname = \"{name}\"\nversion = \"{version}\"\n".encode(),
            "src/lib.rs": f"pub const NAME: &str = \"{name}\";\n".encode(),
        }
        if archive is None:
            buffer = io.BytesIO()
            with tarfile.open(fileobj=buffer, mode="w:gz") as bundle:
                for relative, data in files.items():
                    member = tarfile.TarInfo(f"{name}-{version}/{relative}")
                    member.size = len(data)
                    member.mtime = 0
                    member.mode = 0o644
                    bundle.addfile(member, io.BytesIO(data))
            archive = buffer.getvalue()
        archive_path = self.crates / f"{name}-{version}.crate"
        archive_path.write_bytes(archive)
        checksum = hashlib.sha256(archive).hexdigest()
        directory = self.vendor / (name if unversioned else f"{name}-{version}")
        directory.mkdir(parents=True, exist_ok=True)
        manifest_files = {}
        for relative, data in files.items():
            path = directory / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            manifest_files[relative] = hashlib.sha256(data).hexdigest()
        (directory / ".cargo-checksum.json").write_text(json.dumps({
            "files": manifest_files,
            "package": checksum,
        }), encoding="utf-8")
        self.packages.append({"name": name, "version": version, "checksum": checksum})
        return directory

    def write_lock(self, path=None, packages=None):
        path = path or self.lock
        packages = self.packages if packages is None else packages
        lines = ["version = 4", ""]
        for package in packages:
            lines.extend([
                "[[package]]",
                f"name = \"{package['name']}\"",
                f"version = \"{package['version']}\"",
                "source = \"registry+https://github.com/rust-lang/crates.io-index\"",
                f"checksum = \"{package['checksum']}\"",
                "",
            ])
        lines.extend([
            "[[package]]",
            "name = \"workspace-fixture\"",
            "version = \"0.0.0\"",
            "",
        ])
        path.write_text("\n".join(lines), encoding="utf-8")
        return path

    def test_versioned_vendor_and_shared_lock_entry_pass(self):
        self.add_package("alpha", "1.0.0")
        self.write_lock()
        second = self.write_lock(self.root / "Cargo-second.lock")
        report = verify([self.lock, second], self.vendor, self.crates)
        self.assertEqual(report["status"], "PASS")
        self.assertEqual(report["registryPackages"], 1)
        self.assertEqual(report["packageReferences"], 2)
        self.assertEqual(report["crateArchives"], 1)
        self.assertEqual(report["verifiedFiles"], 2)
        self.assertEqual(report["packages"][0]["checksum"], self.packages[0]["checksum"])
        self.assertEqual(report["lockfiles"][0]["workspacePackages"], 1)

    def test_unique_unversioned_vendor_passes(self):
        self.add_package("alpha", "1.0.0", unversioned=True)
        self.write_lock()
        self.assertEqual(verify([self.lock], self.vendor, self.crates)["status"], "PASS")

    def test_lock_manifest_and_archive_checksum_mismatches_fail(self):
        directory = self.add_package("alpha", "1.0.0")
        self.write_lock()
        manifest_path = directory / ".cargo-checksum.json"
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        manifest["package"] = "0" * 64
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        with self.assertRaisesRegex(VerificationError, "Lock/vendor package checksum mismatch"):
            verify([self.lock], self.vendor, self.crates)
        manifest["package"] = self.packages[0]["checksum"]
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        (self.crates / "alpha-1.0.0.crate").write_bytes(b"tampered archive")
        with self.assertRaisesRegex(VerificationError, "Crate archive hash mismatch"):
            verify([self.lock], self.vendor, self.crates)

    def test_tampered_missing_and_unlisted_files_fail(self):
        directory = self.add_package("alpha", "1.0.0")
        self.write_lock()
        declared = directory / "src/lib.rs"
        original = declared.read_bytes()
        declared.write_bytes(original + b"tampered")
        with self.assertRaisesRegex(VerificationError, "Vendored file hash mismatch"):
            verify([self.lock], self.vendor, self.crates)
        declared.write_bytes(original)
        declared.unlink()
        with self.assertRaisesRegex(VerificationError, "Vendor file set mismatch"):
            verify([self.lock], self.vendor, self.crates)
        declared.write_bytes(original)
        (directory / "unlisted.txt").write_text("extra", encoding="utf-8")
        with self.assertRaisesRegex(VerificationError, "unlisted=.*unlisted.txt"):
            verify([self.lock], self.vendor, self.crates)

    def test_manifest_update_cannot_hide_archive_tamper(self):
        directory = self.add_package("alpha", "1.0.0")
        self.write_lock()
        declared = directory / "src/lib.rs"
        declared.write_bytes(b"tampered but re-hashed in manifest")
        manifest_path = directory / ".cargo-checksum.json"
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        manifest["files"]["src/lib.rs"] = hashlib.sha256(declared.read_bytes()).hexdigest()
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        with self.assertRaisesRegex(VerificationError, "Archive/vendor file hash mismatch"):
            verify([self.lock], self.vendor, self.crates)

    def test_ambiguous_unversioned_vendor_fails(self):
        self.add_package("alpha", "1.0.0", unversioned=True)
        self.add_package("alpha", "2.0.0", unversioned=True)
        self.write_lock()
        with self.assertRaisesRegex(VerificationError, "Ambiguous unversioned vendor directory"):
            verify([self.lock], self.vendor, self.crates)

    def test_both_vendor_layouts_fail(self):
        self.add_package("alpha", "1.0.0")
        (self.vendor / "alpha").mkdir()
        self.write_lock()
        with self.assertRaisesRegex(VerificationError, "Ambiguous both vendor layouts"):
            verify([self.lock], self.vendor, self.crates)

    def test_conflicting_shared_lock_entries_fail(self):
        self.add_package("alpha", "1.0.0")
        self.write_lock()
        conflicting = [dict(self.packages[0], checksum="f" * 64)]
        second = self.write_lock(self.root / "Cargo-second.lock", conflicting)
        with self.assertRaisesRegex(VerificationError, "Conflicting lock entries"):
            verify([self.lock, second], self.vendor, self.crates)

    def test_path_traversal_and_unsupported_source_fail(self):
        directory = self.add_package("alpha", "1.0.0")
        self.write_lock()
        manifest_path = directory / ".cargo-checksum.json"
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        manifest["files"]["../outside"] = "0" * 64
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        with self.assertRaisesRegex(VerificationError, "Unsafe vendored file path"):
            verify([self.lock], self.vendor, self.crates)
        manifest["files"] = {"C:/outside": "0" * 64}
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        with self.assertRaisesRegex(VerificationError, "Unsafe vendored file path"):
            verify([self.lock], self.vendor, self.crates)
        self.lock.write_text("""version = 4
[[package]]
name = \"alpha\"
version = \"1.0.0\"
source = \"git+https://example.invalid/alpha\"
""", encoding="utf-8")
        with self.assertRaisesRegex(VerificationError, "Unsupported non-registry source"):
            verify([self.lock], self.vendor, self.crates)

    def test_archive_path_traversal_fails(self):
        buffer = io.BytesIO()
        with tarfile.open(fileobj=buffer, mode="w:gz") as bundle:
            data = b"outside"
            member = tarfile.TarInfo("alpha-1.0.0/../outside")
            member.size = len(data)
            bundle.addfile(member, io.BytesIO(data))
        self.add_package("alpha", "1.0.0", archive=buffer.getvalue())
        self.write_lock()
        with self.assertRaisesRegex(VerificationError, "Unsafe vendored file path"):
            verify([self.lock], self.vendor, self.crates)

    def test_symlink_vendor_file_fails_when_supported(self):
        directory = self.add_package("alpha", "1.0.0")
        self.write_lock()
        target = directory / "src/lib.rs"
        replacement = directory / "src/replacement.rs"
        replacement.write_bytes(target.read_bytes())
        target.unlink()
        try:
            os.symlink(replacement.name, target)
        except (OSError, NotImplementedError) as error:
            self.skipTest(f"Symlinks unavailable: {error}")
        with self.assertRaisesRegex(VerificationError, "non-symlink"):
            verify([self.lock], self.vendor, self.crates)

    def test_cargo_omitted_git_metadata_is_reported_after_archive_verification(self):
        directory = self.add_package("alpha", "1.0.0", files={
            "Cargo.toml": b"[package]\nname = \"alpha\"\nversion = \"1.0.0\"\n",
            "src/lib.rs": b"pub const NAME: &str = \"alpha\";\n",
            ".gitignore": b"target\n",
            "nested/.gitattributes": b"*.rs text\n",
        })
        manifest_path = directory / ".cargo-checksum.json"
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        for relative in (".gitignore", "nested/.gitattributes"):
            (directory / relative).unlink()
            del manifest["files"][relative]
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        self.write_lock()
        report = verify([self.lock], self.vendor, self.crates)
        self.assertEqual(report["status"], "PASS")
        self.assertEqual(report["cargoOmittedArchiveFiles"], 2)
        self.assertEqual(report["verifiedArchiveFiles"], 2)
        self.assertEqual(report["packages"][0]["cargoOmittedArchiveFiles"], 2)

    def test_other_archive_only_files_still_fail(self):
        directory = self.add_package("alpha", "1.0.0")
        manifest_path = directory / ".cargo-checksum.json"
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        (directory / "src/lib.rs").unlink()
        del manifest["files"]["src/lib.rs"]
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        self.write_lock()
        with self.assertRaisesRegex(VerificationError, "missing=.*src/lib.rs"):
            verify([self.lock], self.vendor, self.crates)

    def test_cli_reports_pass_and_fail(self):
        self.add_package("alpha", "1.0.0")
        self.write_lock()
        arguments = [
            "--vendor", str(self.vendor),
            "--crate-dir", str(self.crates),
            "--lockfile", str(self.lock),
        ]
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(main(arguments), 0)
        self.assertEqual(json.loads(output.getvalue())["status"], "PASS")
        (self.crates / "alpha-1.0.0.crate").unlink()
        error = io.StringIO()
        with contextlib.redirect_stderr(error):
            self.assertEqual(main(arguments), 1)
        self.assertIn("FAIL", error.getvalue())


if __name__ == "__main__":
    unittest.main()
