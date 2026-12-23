import tempfile
import unittest
from pathlib import Path
from runtime_closure import stage

class ClosureTests(unittest.TestCase):
    def test_transitive_and_explicit_roots(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            pkg = root / "pkg"; pkg.mkdir()
            evidence = root / "evidence"; evidence.mkdir()
            for name, deps in {"host.exe": ["llama.dll"], "llama.dll": ["ggml.dll"], "ggml.dll": ["KERNEL32.dll"], "ggml-vulkan.dll": ["ggml.dll"], "llama-common.dll": []}.items():
                (pkg / name).write_bytes(b"x")
                (evidence / (name + ".imports.txt")).write_text("Image has the following dependencies:\n" + "\n".join(deps))
            report = stage(pkg, evidence, root / "out", ["host.exe", "ggml-vulkan.dll"])
            self.assertEqual(report["excluded"], ["llama-common.dll"])
            self.assertEqual(report["bytes"], 4)
            self.assertTrue(report["within_limit"])
