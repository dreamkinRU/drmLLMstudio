"""G-MON-01..06 source invariants for the loopback monitor channel (M2).

Design: docs/engineering/LOOPBACK_MONITOR_DESIGN.md (APPROVED 2026-12-22).
Runtime behavior is validated by the desktop CI build; these invariants pin the
security-critical source properties so a refactor cannot silently drop them.
"""
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MONITOR = ROOT / "apps" / "desktop" / "src-tauri" / "src" / "monitor.rs"
MAIN = ROOT / "apps" / "desktop" / "src-tauri" / "src" / "main.rs"


class LoopbackMonitorInvariants(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.src = MONITOR.read_text(encoding="utf-8")
        cls.main = MAIN.read_text(encoding="utf-8")

    def test_gmon01_bind_loopback_only(self):
        self.assertIn("TcpListener::bind", self.src)
        self.assertIn("127.0.0.1", self.src)
        self.assertNotIn("0.0.0.0", self.src)

    def test_gmon02_auth_on_every_api_route(self):
        self.assertIn('req.path.starts_with("/api/")', self.src)
        self.assertIn("x-monitor-token", self.src)
        self.assertIn("fn token_eq", self.src)
        self.assertIn("401", self.src)

    def test_gmon03_command_allowlist(self):
        for route in ("/api/status", "/api/hardware", "/api/performance",
                      "/api/sessions", "/api/history", "/api/cancel"):
            self.assertIn(route, self.src)
        for forbidden in ("/api/generate", "/api/load", "/api/inference", "model_path"):
            self.assertNotIn(forbidden, self.src)

    def test_gmon04_cancel_through_policy_path(self):
        self.assertIn(".cancel_generation(", self.src)
        self.assertIn(".performance()", self.src)
        self.assertNotIn("local_inference::", self.src)

    def test_gmon05_no_cors_allow_all(self):
        self.assertNotIn("Access-Control-Allow-Origin", self.src)

    def test_gmon06_host_origin_allowlist(self):
        self.assertIn("fn host_allowed", self.src)
        self.assertIn("403", self.src)
        self.assertIn('"origin"', self.src)

    def test_main_wires_monitor_without_moving_security_wiring(self):
        self.assertIn("mod monitor;", self.main)
        self.assertIn("monitor::start(", self.main)
        # g3 security wiring stays in main.rs (also covered by test_g3_integration).
        self.assertIn("ram_bytes: 0", self.main)
        self.assertIn("prepare_protected_release", self.main)
        self.assertIn("inference_available: self.1.available()", self.main)


if __name__ == "__main__":
    unittest.main()
