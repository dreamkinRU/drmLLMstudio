import hashlib
import tempfile
import unittest
from pathlib import Path

from package_modular_preview import BASE, RUNTIME, SKIN, stage


class ModularPreviewPackageTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        root = Path(self.temp.name)
        self.desktop = root / "desktop"
        self.runtime = root / "runtime"
        self.skin = root / "skin"
        self.output = root / "output"
        for directory in (self.desktop, self.runtime, self.skin):
            directory.mkdir()
        for name in BASE:
            (self.desktop / name).write_bytes(("desktop:" + name).encode("ascii"))
        for name in RUNTIME:
            (self.runtime / name).write_bytes(("runtime:" + name).encode("ascii"))
        (self.skin / SKIN[0]).write_bytes(b"skin studio zip fixture")
        digest = hashlib.sha256((self.skin / SKIN[0]).read_bytes()).hexdigest()
        (self.skin / SKIN[1]).write_text(f"{digest}  {SKIN[0]}\n", encoding="ascii")

    def tearDown(self):
        self.temp.cleanup()

    def test_legacy_inventory_without_skin(self):
        stage(self.desktop, self.runtime, self.output)
        expected = set(BASE + RUNTIME + ("SHA256SUMS.txt",))
        self.assertEqual({p.name for p in self.output.iterdir()}, expected)
        self.assertEqual(len(expected), 11)

    def test_skin_assets_stay_outside_updater_manifest(self):
        stage(self.desktop, self.runtime, self.output, self.skin)
        expected = set(BASE + RUNTIME + SKIN + ("SHA256SUMS.txt",))
        self.assertEqual({p.name for p in self.output.iterdir()}, expected)
        self.assertEqual(len(expected), 13)
        lines = (self.output / "SHA256SUMS.txt").read_text(encoding="ascii").splitlines()
        manifest = {}
        for line in lines:
            digest, name = line.split(None, 1)
            manifest[name] = digest
            self.assertEqual(hashlib.sha256((self.output / name).read_bytes()).hexdigest(), digest)
        self.assertEqual(set(manifest), set(BASE + RUNTIME))
        self.assertNotIn(SKIN[0], manifest)
        self.assertNotIn(SKIN[1], manifest)
        external = (self.output / SKIN[1]).read_text(encoding="ascii").split()
        self.assertEqual(external[0], hashlib.sha256((self.output / SKIN[0]).read_bytes()).hexdigest())
        self.assertEqual(external[1], SKIN[0])

    def test_invalid_skin_checksum_is_rejected_before_output(self):
        (self.skin / SKIN[1]).write_text(f"{'0' * 64}  {SKIN[0]}\n", encoding="ascii")
        with self.assertRaisesRegex(ValueError, "Skin Studio checksum mismatch"):
            stage(self.desktop, self.runtime, self.output, self.skin)
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
