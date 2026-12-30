"""Contract regression for isolated compile preparation (no native compile)."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import build_runtime_shader_candidate as build

GENERATOR = '\n'.join((
    r'hdr << "extern const unsigned char " << name << "_data[];\n\n";',
    r'src << "#include \"" << basename(target_hpp) << "\"\n\n";',
    r'src << "const unsigned char " << name << "_data[" << data.size() << "] = {\n" << std::hex;',
    r'src << std::dec << "\n};\n\n";',
))

class IsolatedCandidateTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.crate = self.root / "crate"
        self.crate.mkdir()
        (self.crate / "vulkan-shaders-gen.cpp").write_text(GENERATOR, encoding="utf-8")
        (self.crate / "ggml-vulkan.cpp").write_text("void ggml_vk_instance_init() {}", encoding="utf-8")
        (self.crate / "unchanged.cpp").write_text("unchanged", encoding="utf-8")
        self.manifest = self.crate / ".cargo-checksum.json"
        self.manifest.write_text(json.dumps({"files": build.tree_records(self.crate), "package": "1" * 64}), encoding="utf-8")

    def test_patch_exact_three_files_and_checksum(self):
        before = build.tree_records(self.crate)
        proof = build.patch_verified_vendor(self.crate)
        after = build.tree_records(self.crate)
        manifest = json.loads(self.manifest.read_text())
        self.assertEqual(proof["packageChecksum"], "1" * 64)
        self.assertEqual(set(proof["changes"]), {"vulkan-shaders-gen.cpp", "ggml-vulkan.cpp", "drm-shader-loader.h", ".cargo-checksum.json"})
        self.assertEqual(manifest["files"]["unchanged.cpp"], before["unchanged.cpp"])
        for name in manifest["files"]:
            self.assertEqual(manifest["files"][name], after[name])
        with self.assertRaisesRegex(ValueError, "already patched"):
            build.patch_verified_vendor(self.crate)

    def test_checksum_mismatch_rejected_before_patch(self):
        (self.crate / "ggml-vulkan.cpp").write_text("void ggml_vk_instance_init() {} // changed")
        with self.assertRaisesRegex(ValueError, "checksum mismatch"):
            build.patch_verified_vendor(self.crate)
        self.assertFalse((self.crate / "drm-shader-loader.h").exists())

    def test_unexpected_patch_mutation_rejected(self):
        real_patch = build.shader_pack.patch
        def unexpected(root):
            real_patch(root)
            (root / "unchanged.cpp").write_text("modified")
        with patch.object(build.shader_pack, "patch", unexpected):
            with self.assertRaisesRegex(ValueError, "Unexpected changes"):
                build.patch_verified_vendor(self.crate)

    def test_stage_rejects_mismatched_duplicate_dll(self):
        target = self.root / "target"
        release = target / build.TARGET / "release"
        dlls = release / "build" / "first"
        dlls.mkdir(parents=True)
        (release / "drm-stdio-local-worker.exe").write_bytes(b"worker")
        for name in build.DLLS:
            (dlls / name).write_bytes(name.encode())
        second = dlls.parent / "second"
        second.mkdir()
        (second / build.DLLS[0]).write_bytes(b"different")
        with self.assertRaisesRegex(ValueError, "Ambiguous byte-distinct DLL"):
            build.stage_assets(target, self.root / "assets")

    def test_stage_exact_runtime_inventory(self):
        target = self.root / "target"
        release = target / build.TARGET / "release"
        dlls = release / "build" / "first"
        dlls.mkdir(parents=True)
        (release / "drm-stdio-local-worker.exe").write_bytes(b"worker")
        for name in build.DLLS:
            (dlls / name).write_bytes(name.encode())
        assets = self.root / "assets"
        build.stage_assets(target, assets)
        self.assertEqual({p.name for p in assets.iterdir()}, set(build.DLLS) | {"drm-stdio-local-worker.exe"})

    def test_windows_uppercase_subprocess_environment(self):
        sdk = self.root / ("drm-vulkan-sdk-" + build.SDK_VERSION)
        sdk.mkdir()
        env = {
            "VULKAN_SDK": str(sdk), "LIBCLANG_PATH": str(self.root), "PATH": str(self.root),
            "VCTOOLSVERSION": "14.50.35717", "WINDOWSSDKVERSION": "10.0.26100.0",
            "VSCMD_ARG_TGT_ARCH": "x64", "IMAGEOS": "win25", "IMAGEVERSION": "20261213.340.1",
        }
        cargo, rustc = self.root / "cargo.exe", self.root / "rustc.exe"
        with patch.object(build, "actual_rust", return_value=(cargo, rustc)), \
             patch.object(build, "digest", return_value=build.SDK_ARCHIVE_SHA), \
             patch.object(build.shutil, "which", side_effect=lambda name, **_: str(self.root / (name + ".exe"))), \
             patch.object(build, "command", return_value="version"), \
             patch.dict(build.os.environ, {"RUNNER_TEMP": str(self.root)}):
            tools = build.record_tools(self.crate, self.root, env)
            self.assertEqual(tools["runner"], "win25-20261213.340.1")
            self.assertEqual(tools["msvc"], "14.50.35717")
            self.assertEqual(tools["windowsSdk"], "10.0.26100.0")
            for missing in ("WINDOWSSDKVERSION", "IMAGEVERSION"):
                incomplete = dict(env)
                incomplete.pop(missing)
                with self.assertRaisesRegex(ValueError, missing):
                    build.record_tools(self.crate, self.root, incomplete)
            with self.assertRaisesRegex(ValueError, "VSCMD_ARG_TGT_ARCH"):
                build.record_tools(self.crate, self.root, env | {"VSCMD_ARG_TGT_ARCH": "arm64"})

    def test_non_hosted_compile_refused(self):
        with patch.dict(build.os.environ, {"GITHUB_ACTIONS": "false"}):
            with self.assertRaisesRegex(ValueError, "owner-approved"):
                build.guard(self.crate, self.root / "candidate", "a" * 40, "compile")

    def test_same_size_input_tamper_detected(self):
        before = build.json_digest(build.tree_records(self.crate))
        (self.crate / "unchanged.cpp").write_bytes(b"UNchanged")
        self.assertNotEqual(before, build.json_digest(build.tree_records(self.crate)))

if __name__ == "__main__":
    unittest.main()

