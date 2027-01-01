from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / ".github" / "workflows" / "desktop-candidate.yml"
CACHE_CONDITION = "env.DRM_CACHE_ENABLED == 'true'"
CACHE_EXPRESSION = "${{ github.event_name != 'workflow_dispatch' || !inputs.disable_cache }}"


class DesktopCacheValidationTests(unittest.TestCase):
    def setUp(self):
        self.text = WORKFLOW.read_text(encoding="utf-8")
        self.lines = self.text.splitlines()
        self.desktop = self.text.split("\n  desktop:\n", 1)[1].split("\n  publish:\n", 1)[0]

    def step(self, name):
        start = self.lines.index("      - name: " + name)
        end = next((i for i in range(start + 1, len(self.lines)) if self.lines[i].startswith("      - ")), len(self.lines))
        return "\n".join(self.lines[start:end])

    def cache_steps(self):
        lines = self.desktop.splitlines()
        result = []
        for index, line in enumerate(lines):
            if "uses: actions/cache" not in line:
                continue
            start = next(i for i in range(index, -1, -1) if lines[i].startswith("      - "))
            end = next((i for i in range(index + 1, len(lines)) if lines[i].startswith("      - ")), len(lines))
            result.append("\n".join(lines[start:end]))
        return result

    def test_cold_input_is_opt_in_and_default_preserves_cache(self):
        inputs = self.text.split("    inputs:\n", 1)[1].split("\npermissions:", 1)[0]
        self.assertIn("disable_cache:", inputs)
        self.assertIn("required: false", inputs)
        self.assertIn("type: boolean", inputs)
        self.assertIn("default: false", inputs)
        self.assertEqual(self.text.count(CACHE_EXPRESSION), 2)
        self.assertIn("timeout-minutes: ${{ github.event_name == 'workflow_dispatch' && inputs.disable_cache && 60 || 30 }}", self.desktop)

    def test_every_desktop_cache_action_has_cold_guard(self):
        steps = self.cache_steps()
        expected = (
            "Restore shared npm download archives",
            "Restore Rust 1.100.1 toolchain",
            "Save Rust toolchain",
            "Save shared npm download archives",
            "Restore shared Cargo download archives",
            "Restore exact native worker binary",
            "Restore independent worker test evidence",
            "Restore compact compiler tools",
            "Save compact compiler tools",
            "Restore incremental native target",
            "Restore incremental modular native target",
            "Save independent worker test evidence",
            "Restore exact accepted Desktop executable",
            "Save shared Cargo download archives",
            "Cache compiled desktop outputs for exact inputs",
            "Restore pinned acceptance GGUF",
            "Save pinned acceptance GGUF",
            "Save accepted incremental native target",
            "Save accepted incremental modular native target",
            "Save accepted native worker",
            "Save exact accepted Desktop executable",
        )
        self.assertCountEqual([step.splitlines()[0].removeprefix("      - name: ") for step in steps], expected)
        self.assertNotIn("desktop_v2", self.desktop)
        for step in steps:
            self.assertIn("if: " + CACHE_CONDITION, step)

    def test_cold_mode_disables_remote_and_local_compiler_cache(self):
        self.assertIn("SCCACHE_GHA_ENABLED: " + CACHE_EXPRESSION, self.text)
        self.assertEqual(self.desktop.count("SCCACHE_GHA_ENABLED: ${{ env.DRM_CACHE_ENABLED }}"), 2)
        self.assertEqual(self.desktop.count("RUSTC_WRAPPER: ${{ env.DRM_CACHE_ENABLED == 'true' && 'sccache' || '' }}"), 2)
        self.assertIn("run: sccache --show-stats", self.desktop)

    def test_required_build_and_test_steps_remain_enabled(self):
        names = (
            "Validate desktop Tauri IPC permissions and command manifest",
            "Validate Portable update and rollback on Windows PowerShell 5.1",
            "Test Skin Studio release package and loopback launcher",
            "Build native CPU/Vulkan GGUF worker for Portable",
            "Test local resident terminal telemetry",
            "Native integration tests",
            "Build executable",
            "Native executable smoke",
            "Accept real GGUF, Stop and SQLite from Portable folder",
            "Verify the emitted Portable files and run executable",
        )
        for name in names:
            step = self.step(name)
            self.assertNotIn("if: " + CACHE_CONDITION, step)
            self.assertNotIn("&& (" + CACHE_CONDITION + ")", step)

    def test_cold_mode_is_recorded_and_tested_in_desktop_job(self):
        self.assertIn("Cache restore/save enabled=${{ env.DRM_CACHE_ENABLED }}", self.desktop)
        self.assertIn('python -m unittest discover -s tools/engineering -p "test_desktop_cache_validation.py" -v', self.desktop)

    def test_native_route_skips_theme_but_fails_closed_for_old_classifier(self):
        expected = "if: needs.scope.outputs.full == 'true' && needs.scope.outputs.native != 'false'"
        self.assertIn(expected, self.desktop)
        self.assertIn("native: ${{ steps.classify.outputs.native }}", self.text)
        self.assertIn("'full=true' 'native=true'", self.text)
        core = (ROOT / ".github" / "workflows" / "core-candidate.yml").read_text(encoding="utf-8")
        self.assertIn(expected, core)
        self.assertIn("native: ${{ steps.classify.outputs.native }}", core)
        self.assertIn("'full=true' 'native=true'", core)


if __name__ == "__main__":
    unittest.main()
