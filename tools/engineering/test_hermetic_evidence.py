from __future__ import annotations

import json
from pathlib import Path
import tempfile
import unittest

from tools.engineering import hermetic_evidence


SOURCE = "a" * 40


class HermeticEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary.name)
        self.source = self.root / "source"
        self.cargo_home = self.root / "cargo-home"
        self.vendor = self.root / "vendor"
        self.crates = self.root / "crates"
        self.evidence = self.root / "evidence"
        for directory in (self.source, self.cargo_home, self.vendor, self.crates, self.evidence):
            directory.mkdir(parents=True)
        for relative in (
            "tools/llama-native/Cargo.lock",
            "tools/llama-native/Cargo.toml",
            "tools/llama-native/src/bin/drm-stdio-local-worker.rs",
            "crates/drm-llm/Cargo.toml",
        ):
            path = self.source / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(relative, encoding="utf-8")
        package = self.vendor / "alpha-1.0.0"
        package.mkdir()
        (package / "Cargo.toml").write_text("[package]\n", encoding="utf-8")
        cache = self.cargo_home / "registry/cache/index"
        cache.mkdir(parents=True)
        (cache / "alpha-1.0.0.crate").write_bytes(b"crate")
        self.vendor_config = self.root / "vendor-config.toml"
        self.vendor_config.write_text("# cargo vendor output\n", encoding="utf-8")
        self.build_script = self.root / "offline-build.cmd"
        self.build_script.write_text("cargo build --offline\n", encoding="ascii")
        self.worker = self.root / "worker.exe"
        self.worker.write_bytes(b"MZ" + b"\0" * 32)
        self.tool_versions = self.evidence / "tool-versions.txt"
        self.tool_versions.write_text("rustc 1.100.1\n", encoding="utf-8")
        self.verify = self.evidence / "verify-locks.json"
        self.verify.write_text(json.dumps({"schema": "drm.verify-locks.v1", "status": "PASS", "registryPackages": 1}), encoding="utf-8")
        self.firewall = self.evidence / "firewall.json"
        self._write_firewall()

    def tearDown(self):
        self.temporary.cleanup()

    def _write_firewall(self, after=False):
        self.firewall.write_text(json.dumps({
            "schema": "drm.hermetic-network.v1",
            "status": "PASS",
            "before": {"present": False},
            "during": {"present": True, "enabled": True, "action": "Block", "direction": "Outbound"},
            "after": {"present": after},
            "cargoOffline": "true",
            "loopbackProxy": {
                "HTTP_PROXY": "http://127.0.0.1:9",
                "HTTPS_PROXY": "http://127.0.0.1:9",
                "ALL_PROXY": "http://127.0.0.1:9",
                "NO_PROXY": "127.0.0.1,localhost",
            },
        }), encoding="utf-8")

    def _prepare(self):
        result = hermetic_evidence.main([
            "prepare", "--cargo-home", str(self.cargo_home), "--vendor", str(self.vendor), "--crate-dir", str(self.crates)
        ])
        self.assertEqual(result, 0)

    def _capture(self):
        output = self.evidence / "hermetic-worker-build.json"
        result = hermetic_evidence.main([
            "capture", "--root", str(self.source), "--evidence", str(self.evidence), "--vendor", str(self.vendor),
            "--vendor-config", str(self.vendor_config), "--cargo-config", str(self.cargo_home / "config.toml"),
            "--build-script", str(self.build_script), "--worker", str(self.worker), "--verify-locks", str(self.verify),
            "--firewall", str(self.firewall), "--tool-versions", str(self.tool_versions), "--source-sha", SOURCE,
            "--runner-image", "Windows-Server-2025", "--output", str(output),
        ])
        return result, output

    def test_prepare_and_capture_positive_evidence(self):
        self._prepare()
        self.assertEqual((self.crates / "alpha-1.0.0.crate").read_bytes(), b"crate")
        config = (self.cargo_home / "config.toml").read_text(encoding="utf-8")
        self.assertIn("replace-with = \"vendored-sources\"", config)
        self.assertIn("offline = true", config)
        result, output = self._capture()
        self.assertEqual(result, 0)
        report = json.loads(output.read_text(encoding="utf-8"))
        self.assertEqual(report["status"], "PASS_OFFLINE_CPU_WORKER_COMPILE_ONLY")
        self.assertEqual(report["features"], ["local-worker"])
        self.assertEqual(report["runtimeShaderVulkanStatus"], "NOT_RUN")
        self.assertEqual(report["physicalWindows10Rx7800Xt"], "NOT_RUN")
        self.assertEqual(report["vendorTree"]["files"], 1)
        self.assertEqual(len(report["files"]), 11)
        self.assertTrue(all(len(item["sha256"]) == 64 for item in report["files"]))

    def test_firewall_cleanup_is_mandatory(self):
        self._prepare()
        self._write_firewall(after=True)
        result, output = self._capture()
        self.assertEqual(result, 1)
        self.assertFalse(output.exists())

    def test_lock_verification_failure_is_rejected(self):
        self._prepare()
        self.verify.write_text(json.dumps({"schema": "drm.verify-locks.v1", "status": "FAIL", "registryPackages": 1}), encoding="utf-8")
        result, output = self._capture()
        self.assertEqual(result, 1)
        self.assertFalse(output.exists())

    def test_duplicate_crate_archive_names_fail(self):
        other = self.cargo_home / "registry/cache/other"
        other.mkdir()
        (other / "alpha-1.0.0.crate").write_bytes(b"duplicate")
        result = hermetic_evidence.main([
            "prepare", "--cargo-home", str(self.cargo_home), "--vendor", str(self.vendor), "--crate-dir", str(self.crates)
        ])
        self.assertEqual(result, 1)
        self.assertEqual(list(self.crates.iterdir()), [])

    def test_nonempty_crate_directory_fails_closed(self):
        (self.crates / "stale").write_text("stale", encoding="utf-8")
        result = hermetic_evidence.main([
            "prepare", "--cargo-home", str(self.cargo_home), "--vendor", str(self.vendor), "--crate-dir", str(self.crates)
        ])
        self.assertEqual(result, 1)

    def test_workflow_is_path_filtered_windows_offline_cpu_only(self):
        workflow = (Path(__file__).resolve().parents[2] / ".github/workflows/hermetic-worker.yml").read_text(encoding="utf-8")
        self.assertIn("workflow_dispatch:", workflow)
        self.assertIn("pull_request:", workflow)
        self.assertIn("paths:", workflow)
        self.assertNotRegex(workflow, r"(?m)^  push:")
        self.assertNotIn("pull_request_target", workflow)
        self.assertIn("windows-2025-vs2026", workflow)
        self.assertIn("cargo +1.100.1 vendor", workflow)
        self.assertIn("--versioned-dirs", workflow)
        self.assertIn("--locked --offline", workflow)
        self.assertIn("--features local-worker --bin drm-stdio-local-worker", workflow)
        self.assertNotIn("--features local-worker,vulkan", workflow)
        self.assertIn("New-NetFirewallRule", workflow)
        self.assertIn("finally", workflow)
        self.assertIn("Remove-NetFirewallRule", workflow)
        self.assertIn("verify_locks.py", workflow)
        self.assertIn("hermetic-worker-build.json", workflow)
        self.assertLess(workflow.index("cargo +1.100.1 vendor"), workflow.index("Deny outbound network"))


if __name__ == "__main__":
    unittest.main()
