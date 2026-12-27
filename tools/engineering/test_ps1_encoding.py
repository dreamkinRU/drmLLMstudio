import subprocess
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BOM = b"\xef\xbb\xbf"


def tracked_ps1_files():
    out = subprocess.run(
        ["git", "-C", str(REPO), "ls-files", "*.ps1"],
        capture_output=True, text=True, check=True,
    ).stdout
    return [REPO / line for line in out.splitlines() if line]


class Ps1EncodingTests(unittest.TestCase):
    def test_ps1_with_non_ascii_has_utf8_bom(self):
        offenders = []
        for path in tracked_ps1_files():
            data = path.read_bytes()
            if any(byte > 0x7F for byte in data) and not data.startswith(BOM):
                offenders.append(str(path.relative_to(REPO)))
        self.assertEqual(offenders, [])

    def test_cyrillic_runbooks_have_bom(self):
        for name in (
            "docs/quality/UPDATER_ACCEPTANCE_WIN10.ps1",
            "docs/quality/PHYSICAL_ACCEPTANCE_WIN10.ps1",
        ):
            with self.subTest(script=name):
                data = (REPO / name).read_bytes()
                self.assertTrue(any(byte > 0x7F for byte in data))
                self.assertTrue(data.startswith(BOM))

    def test_updater_acceptance_scripts_have_bom(self):
        for name in (
            "apps/desktop/src-tauri/src/portable_update.ps1",
            "apps/desktop/scripts/test_portable_update.ps1",
            "apps/desktop/scripts/accept_stable_release.ps1",
            "docs/quality/UPDATER_ACCEPTANCE_WIN10.ps1",
        ):
            with self.subTest(script=name):
                self.assertTrue((REPO / name).read_bytes().startswith(BOM))

    def test_benchmark_lab_powershell_has_bom(self):
        for name in (
            "tools/llama-native/bench/BenchmarkLab.psm1",
            "tools/llama-native/bench/Invoke-BenchmarkLab.ps1",
            "tools/llama-native/bench/Test-BenchmarkLab.ps1",
        ):
            with self.subTest(script=name):
                self.assertTrue((REPO / name).read_bytes().startswith(BOM))


if __name__ == "__main__":
    unittest.main()
