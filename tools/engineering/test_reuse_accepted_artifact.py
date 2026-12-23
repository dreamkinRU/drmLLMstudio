import hashlib
import tempfile
import unittest
from pathlib import Path
from reuse_accepted_artifact import verify_files

class ArtifactTests(unittest.TestCase):
    def test_inventory_and_tampering(self):
        names = ("drmLLMstudio.exe", "README.md", "drm-stdio-local-worker.exe",
                 "ggml-base.dll", "ggml-cpu.dll", "ggml-vulkan.dll", "ggml.dll",
                 "llama-common.dll", "llama.dll", "drm-shaders.pack")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in names:
                (root / name).write_bytes(name.encode())
            (root / "SHA256SUMS.txt").write_text("".join(
                hashlib.sha256(name.encode()).hexdigest() + "  " + name + "\n"
                for name in names))
            verify_files(root)
            (root / "drm-shaders.pack").write_bytes(b"tampered")
            with self.assertRaises(SystemExit):
                verify_files(root)
            (root / "drm-shaders.pack").write_bytes(b"drm-shaders.pack")
            (root / "extra.dll").touch()
            with self.assertRaises(SystemExit):
                verify_files(root)
            (root / "extra.dll").unlink()
            (root / "ggml.dll").unlink()
            with self.assertRaises((SystemExit, FileNotFoundError)):
                verify_files(root)

if __name__ == "__main__":
    unittest.main()
