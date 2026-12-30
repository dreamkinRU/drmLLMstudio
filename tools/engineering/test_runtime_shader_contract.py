"""Negative/positive integrity-only cases; no Rust, Vulkan SDK or GPU required."""
import contextlib
import hashlib
import io
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch
import zlib

from runtime_shader_contract import (
    COMPILE_SOURCE_FILES, RUNTIME, SOURCE_FILES, TOOLCHAIN, _atomic_json,
    _pe_imports, inspect_candidate, main, make_candidate, plan, source_identity,
    verify_candidate, verify_release,
)

VALID_CARGO = """
[package]
name = "drm-llama-native"
version = "0.0.0"

[features]
local-worker = []
vulkan = ["llama-cpp-2/vulkan", "llama-cpp-sys-2/vulkan"]

[dependencies]
llama-cpp-2 = { version = "=0.1.161", default-features = false }
llama-cpp-sys-2 = { version = "=0.1.161", default-features = false }

[[bin]]
name = "drm-stdio-local-worker"
path = "src/bin/drm-stdio-local-worker.rs"
required-features = ["local-worker"]
"""

VALID_LOCK = """
[[package]]
name = "llama-cpp-2"
version = "0.1.161"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "1111111111111111111111111111111111111111111111111111111111111111"

[[package]]
name = "llama-cpp-sys-2"
version = "0.1.161"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "2222222222222222222222222222222222222222222222222222222222222222"
"""


def pe_fixture(imports=()):
    data = bytearray(1024)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 60, 64)
    data[64:68] = b"PE\0\0"
    struct.pack_into("<HHIIIHH", data, 68, 0x8664, 1, 0, 0, 0, 240, 2)
    struct.pack_into("<HBB", data, 88, 0x20b, 14, 0)
    struct.pack_into("<I", data, 196, 16)
    descriptor_bytes = (len(imports) + 1) * 20
    struct.pack_into("<II", data, 208, 0x2000, descriptor_bytes)
    struct.pack_into("<8sIIII", data, 328, b".idata\0\0", 512, 0x2000, 512, 512)
    cursor = descriptor_bytes
    for index, name in enumerate(imports):
        encoded = name.encode("ascii") + b"\0"
        struct.pack_into("<IIIII", data, 512 + index * 20, 0, 0, 0, 0x2000 + cursor, 0x2000 + 400 + index * 8)
        data[512 + cursor:512 + cursor + len(encoded)] = encoded
        cursor += len(encoded)
    return data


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
        for name in COMPILE_SOURCE_FILES:
            path = self.source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            if name == "tools/llama-native/Cargo.toml":
                path.write_text(VALID_CARGO)
            elif name == "tools/llama-native/Cargo.lock":
                path.write_text(VALID_LOCK)
            else:
                path.write_bytes((name + " test input").encode())
        for name in RUNTIME:
            data = b"DRMSPK01" + struct.pack("<I", 1) if name == "drm-shaders.pack" else (name + " binary").encode()
            (self.assets / name).write_bytes(data)

    def receipt(self):
        return make_candidate(self.source, self.sha, self.assets)

    def write_pe_assets(self):
        dependencies = {
            "drm-stdio-local-worker.exe": ["llama.dll", "KERNEL32.dll"],
            "ggml-base.dll": ["KERNEL32.dll"],
            "ggml-cpu.dll": ["ggml-base.dll"],
            "ggml-vulkan.dll": ["ggml.dll", "cabinet.dll", "VULKAN-1.dll"],
            "ggml.dll": ["ggml-base.dll", "ggml-cpu.dll"],
            "llama-common.dll": ["ggml-base.dll"],
            "llama.dll": ["ggml.dll", "llama-common.dll"],
        }
        for name, imports in dependencies.items():
            (self.assets / name).write_bytes(pe_fixture(imports))

    def write_raw_pack(self):
        raw = self.root / "raw"
        raw.mkdir(exist_ok=True)
        for name in ("alpha", "beta"):
            data = b"\x03\x02\x23\x07" + struct.pack("<4I", 0x10000, 0, 1, 0)
            if name == "beta":
                data += b"\0\0\0\0"
            (raw / (name + ".spv")).write_bytes(data)
        files = sorted(raw.glob("*.spv"))
        pack = bytearray(b"DRMSPK01" + struct.pack("<I", len(files)))
        for path in files:
            data = path.read_bytes()
            name = path.stem.encode("ascii")
            packed = b"\x01"
            pack += struct.pack("<IIII", len(name), len(data), len(packed), zlib.crc32(data))
            pack += name + packed
        (self.assets / "drm-shaders.pack").write_bytes(pack)
        return raw

    def test_windows_crlf_lockfile_preserves_raw_fingerprint(self):
        lock = self.source / "tools/llama-native/Cargo.lock"
        lock.write_bytes(VALID_LOCK.encode("utf-8"))
        lf = plan(self.source, self.sha)
        lock.write_bytes(VALID_LOCK.replace("\n", "\r\n").encode("utf-8"))
        crlf = plan(self.source, self.sha)
        self.assertEqual(lf["upstreamPackages"], crlf["upstreamPackages"])
        self.assertNotEqual(lf["identity"]["inputSha256"]["tools/llama-native/Cargo.lock"],
                            crlf["identity"]["inputSha256"]["tools/llama-native/Cargo.lock"])

    def test_roundtrip(self):
        receipt = self.receipt()
        self.assertEqual(len(receipt["assets"]), 8)
        self.assertEqual(receipt["status"], "CANDIDATE_UNVERIFIED")
        verify_candidate(receipt, self.assets, self.source)
        self.assertEqual(plan(self.source, self.sha)["status"], "PLAN_ONLY_NOT_RUN")

    def test_reject_tamper(self):
        receipt = self.receipt()
        (self.assets / "ggml-vulkan.dll").write_bytes(b"corrupt")
        with self.assertRaisesRegex(ValueError, "bytes differ"):
            verify_candidate(receipt, self.assets)

    def test_reject_missing_extra_and_case_mismatch(self):
        receipt = self.receipt()
        (self.assets / "extra.txt").write_text("hello")
        with self.assertRaises(ValueError):
            verify_candidate(receipt, self.assets)
        (self.assets / "extra.txt").unlink()
        path = self.assets / "llama.dll"
        path.rename(self.assets / "LLAMA.dll")
        with self.assertRaises(ValueError):
            verify_candidate(receipt, self.assets)
        (self.assets / "LLAMA.dll").rename(path)
        path.unlink()
        with self.assertRaises(ValueError):
            verify_candidate(receipt, self.assets)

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
        receipt = self.receipt()
        (self.source / SOURCE_FILES[0]).write_text("changed")
        with self.assertRaisesRegex(ValueError, "Source fingerprint changed"):
            verify_candidate(receipt, self.assets, self.source)

    def test_reject_wrong_toolchain_and_source_provenance(self):
        receipt = self.receipt()
        receipt["identity"]["toolchain"] = {**TOOLCHAIN, "rust": "nightly"}
        with self.assertRaisesRegex(ValueError, "toolchain"):
            verify_candidate(receipt, self.assets)
        receipt = self.receipt()
        receipt["status"] = "SOURCE_BUILT_VERIFIED"
        with self.assertRaisesRegex(ValueError, "trusted"):
            verify_candidate(receipt, self.assets)

    def test_reject_forged_hashes(self):
        receipt = self.receipt()
        receipt["assets"]["ggml.dll"]["sha256"] = "f" * 64
        with self.assertRaisesRegex(ValueError, "group digest"):
            verify_candidate(receipt, self.assets)
        receipt = self.receipt()
        receipt["assets"]["ggml.dll"]["bytes"] = True
        with self.assertRaisesRegex(ValueError, "digest entry"):
            verify_candidate(receipt, self.assets)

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

    def test_verify_release_rejects_symlink_asset(self):
        import hashlib, os
        sums = self.root / "SHA256SUMS.txt"
        target = self.assets / "ggml.dll"
        link = self.assets / "evil.exe"
        digest = hashlib.sha256(target.read_bytes()).hexdigest()
        os.symlink(target, link)
        sums.write_text(f"{digest}  evil.exe\n")
        try:
            with self.assertRaisesRegex(ValueError, "symlink"):
                verify_release(self.assets, sums)
        finally:
            os.unlink(link)

    def test_verify_release_allows_extra_files_and_rejects_missing(self):
        import hashlib
        sums = self.root / "SHA256SUMS.txt"
        entry = self.assets / "drmLLMstudio.exe"
        digest = hashlib.sha256(entry.read_bytes() if entry.exists() else b"x").hexdigest()
        if not entry.exists():
            entry.write_bytes(b"x")
            digest = hashlib.sha256(b"x").hexdigest()
        sums.write_text(f"{digest}  drmLLMstudio.exe\n")
        (self.assets / "drmSkinStudio.zip").write_bytes(b"optional skin asset")
        matched = verify_release(self.assets, sums)
        self.assertEqual(set(matched), {"drmLLMstudio.exe"})
        (self.assets / "drmLLMstudio.exe").unlink()
        with self.assertRaisesRegex(ValueError, "missing"):
            verify_release(self.assets, sums)

    def test_verify_release_parses_comments_and_star_markers(self):
        import hashlib
        sums = self.root / "SHA256SUMS.txt"
        entry = self.assets / "README.md"
        if not entry.exists():
            entry.write_bytes(b"readme")
        digest = hashlib.sha256(entry.read_bytes()).hexdigest()
        sums.write_text(f"# release manifest v0.1.20\n{digest} *README.md\n")
        matched = verify_release(self.assets, sums)
        self.assertEqual(matched, {"README.md": digest})

    def test_verify_release_cli_dispatch(self):
        sums = self.root / "SHA256SUMS.txt"
        sums.write_text("".join(
            f"{hashlib.sha256((self.assets / name).read_bytes()).hexdigest()}  {name}\n"
            for name in RUNTIME
        ))
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            result = main(["verify-release", "--assets", str(self.assets), "--sums", str(sums)])
        self.assertEqual(result, 0)
        self.assertIn("PASS release manifest: 8 assets", output.getvalue())

    def test_hermetic_plan_is_read_only_and_fail_closed(self):
        before = {str(path.relative_to(self.source)): path.read_bytes() for path in self.source.rglob("*") if path.is_file()}
        with patch("runtime_shader_contract.subprocess.run") as run:
            result = plan(self.source, self.sha)
        run.assert_not_called()
        self.assertEqual(result["planSchema"], "drm.runtime-shader-hermetic-plan.v1")
        self.assertFalse(result["executionAllowed"])
        self.assertEqual(result["upstreamPackages"]["llama-cpp-sys-2"]["version"], "0.1.161")
        self.assertFalse(result["dependencyDag"]["shaderOnlyRebuildAllowed"])
        self.assertEqual(result["toolPins"]["status"], "INCOMPLETE_OWNER_PIN_REQUIRED")
        after = {str(path.relative_to(self.source)): path.read_bytes() for path in self.source.rglob("*") if path.is_file()}
        self.assertEqual(after, before)

    def test_plan_rejects_duplicate_upstream_package(self):
        with (self.source / "tools/llama-native/Cargo.lock").open("a") as lock:
            lock.write("""
[[package]]
name = "llama-cpp-sys-2"
version = "0.1.161"
checksum = "3333333333333333333333333333333333333333333333333333333333333333"
""")
        with self.assertRaisesRegex(ValueError, "exactly one"):
            plan(self.source, self.sha)

    def test_pe_import_parser_and_malformed(self):
        _, imports = _pe_imports(pe_fixture(["KERNEL32.dll", "ggml.dll"]))
        self.assertEqual(imports, ["ggml.dll", "KERNEL32.dll"])
        bad = pe_fixture(["KERNEL32.dll"])
        struct.pack_into("<I", bad, 512 + 12, 0x9000)
        with self.assertRaisesRegex(ValueError, "Unmapped PE RVA"):
            _pe_imports(bad)
        with self.assertRaises(ValueError):
            _pe_imports(pe_fixture(["KERNEL32.dll"])[:600])

    def test_static_inspection(self):
        self.write_pe_assets()
        raw = self.write_raw_pack()
        report = inspect_candidate(self.source, self.sha, self.assets, raw)
        self.assertEqual(report["status"], "INSPECTION_ONLY_NOT_EXECUTED")
        self.assertEqual(report["pe"]["localEdges"]["drm-stdio-local-worker.exe"], ["llama.dll"])
        self.assertIn("kernel32.dll", report["pe"]["systemDependencies"])
        self.assertIn("cabinet.dll", report["pe"]["systemDependencies"])
        self.assertEqual(set(report["loaderPack"]["rawShaders"]), {"alpha", "beta"})
        self.assertEqual(report["loaderPack"]["status"], "STATIC_METADATA_MATCH_DECODE_AND_LOADER_EXECUTION_NOT_RUN")

    def test_inspect_cli_dispatch(self):
        self.write_pe_assets()
        raw = self.write_raw_pack()
        output = io.StringIO()
        with patch("runtime_shader_contract._head", return_value=self.sha), contextlib.redirect_stdout(output):
            result = main([
                "inspect-candidate", "--source", str(self.source),
                "--assets", str(self.assets), "--raw-spv", str(raw),
            ])
        self.assertEqual(result, 0)
        report = json.loads(output.getvalue())
        self.assertEqual(report["schema"], "drm.runtime-shader-inspection.v1")
        self.assertEqual(report["status"], "INSPECTION_ONLY_NOT_EXECUTED")

    def test_inspection_allows_only_pinned_windows_api_set(self):
        self.write_pe_assets()
        raw = self.write_raw_pack()
        worker = self.assets / "drm-stdio-local-worker.exe"
        worker.write_bytes(pe_fixture(["llama.dll", "API-MS-Win-Core-Synch-l1-2-0.dll"]))
        report = inspect_candidate(self.source, self.sha, self.assets, raw)
        self.assertIn("api-ms-win-core-synch-l1-2-0.dll", report["pe"]["systemDependencies"])
        self.assertEqual(report["pe"]["systemVersionCompatibility"], "NOT_VERIFIED")
        worker.write_bytes(pe_fixture(["llama.dll", "api-ms-win-fake-l1-2-0.dll"]))
        with self.assertRaisesRegex(ValueError, "Unresolved PE dependency"):
            inspect_candidate(self.source, self.sha, self.assets, raw)

    def test_inspection_rejects_unresolved_pe_dependency(self):
        self.write_pe_assets()
        raw = self.write_raw_pack()
        (self.assets / "drm-stdio-local-worker.exe").write_bytes(pe_fixture(["missing.dll"]))
        with self.assertRaisesRegex(ValueError, "Unresolved PE dependency"):
            inspect_candidate(self.source, self.sha, self.assets, raw)

    def test_inspection_rejects_loader_pack_mismatch(self):
        self.write_pe_assets()
        raw = self.write_raw_pack()
        path = raw / "alpha.spv"
        path.write_bytes(path.read_bytes() + b"\0\0\0\0")
        with self.assertRaisesRegex(ValueError, "bytes mismatch"):
            inspect_candidate(self.source, self.sha, self.assets, raw)

    def test_inspection_rejects_trailing_pack_data(self):
        self.write_pe_assets()
        raw = self.write_raw_pack()
        with (self.assets / "drm-shaders.pack").open("ab") as pack:
            pack.write(b"x")
        with self.assertRaisesRegex(ValueError, "Trailing shader pack data"):
            inspect_candidate(self.source, self.sha, self.assets, raw)


if __name__ == "__main__":
    unittest.main()
