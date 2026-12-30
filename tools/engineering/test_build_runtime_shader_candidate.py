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

    def test_native_msvc_scratch_paths(self):
        from pathlib import PureWindowsPath
        root = PureWindowsPath(r"D:\a\_temp\rs-52737413193")
        scratch = PureWindowsPath(r"release\build\llama-cpp-sys-2\ee3649376845bdef\out\build\ggml\src\ggml-vulkan\vulkan-shaders-gen-prefix\src\vulkan-shaders-gen-build\CMakeFiles\CMakeScratch\TryCompile-pwg6g4\CMakeFiles\cmTC_e6a6f.dir")
        old = root / "target" / build.TARGET / scratch / "vc140.pdb"
        self.assertEqual(len(str(old)), 266)
        with patch.dict(build.os.environ, {"CARGO_BUILD_TARGET": "wrong-target"}):
            env = build.cargo_env(root, "rustc")
        self.assertNotIn("CARGO_BUILD_TARGET", env)
        directory = PureWindowsPath(env["CARGO_TARGET_DIR"]) / scratch
        for name in ("vc140.pdb", "testCCompiler.c.obj", "testCXXCompiler.cxx.obj"):
            self.assertLess(len(str(directory / name)), 260)
        self.assertNotIn("--target", build.native_args("cargo"))

    def test_native_host_must_be_x64_msvc(self):
        build.require_host("rustc 1.100.1\r\nhost: x86_64-pc-windows-msvc\r\n")
        for host in ("", "host: aarch64-pc-windows-msvc", "host: x86_64-pc-windows-gnu"):
            with self.assertRaises(ValueError):
                build.require_host(host)

    def test_stage_rejects_mismatched_duplicate_dll(self):
        target = self.root / "target"
        release = target / "release"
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
        release = target / "release"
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

    def test_owner_repeat_is_bound_to_commit_and_repository(self):
        sha = "a" * 40
        env = dict(GITHUB_REPOSITORY=build.REPOSITORY, DBM_EVENT_REPOSITORY=build.REPOSITORY,
                   GITHUB_ACTOR="dreamkinRU", GITHUB_TRIGGERING_ACTOR="dreamkinRU",
                   DBM_REQUESTED_SHA=sha, DBM_SOURCE_SHA=sha, GITHUB_RUN_ATTEMPT="2",
                   GITHUB_EVENT_NAME="pull_request", GITHUB_HEAD_REF="feature/native")
        self.assertTrue(build.allowed_event(env, sha))
        for key in env:
            with self.subTest(key=key):
                self.assertFalse(build.allowed_event(env | {key: ""}, sha))
        self.assertFalse(build.allowed_event(env | {"DBM_EVENT_REPOSITORY": "other/repo"}, sha))
        self.assertFalse(build.allowed_event(env | {"GITHUB_TRIGGERING_ACTOR": "other"}, sha))
        self.assertFalse(build.allowed_event(env, "b" * 40))

    def test_dispatch_requires_matching_branch_sha(self):
        sha = "b" * 40
        env = dict(GITHUB_REPOSITORY=build.REPOSITORY, DBM_EVENT_REPOSITORY=build.REPOSITORY,
                   GITHUB_ACTOR="dreamkinRU", GITHUB_TRIGGERING_ACTOR="dreamkinRU",
                   DBM_REQUESTED_SHA=sha, DBM_SOURCE_SHA=sha, GITHUB_RUN_ATTEMPT="1",
                   GITHUB_EVENT_NAME="workflow_dispatch", GITHUB_SHA=sha, GITHUB_REF="refs/heads/work")
        self.assertTrue(build.allowed_event(env, sha))
        for key, value in (("GITHUB_REF", "refs/tags/release"), ("GITHUB_SHA", "c" * 40),
                           ("DBM_REQUESTED_SHA", "c" * 40), ("GITHUB_EVENT_NAME", "push")):
            self.assertFalse(build.allowed_event(env | {key: value}, sha))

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

