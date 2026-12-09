import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("measure.py").resolve()

class MeasurementTests(unittest.TestCase):
    def test_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            root.mkdir()
            for args in (["init"], ["-c", "user.name=Test", "-c",
                         "user.email=test@example.invalid", "commit", "--allow-empty", "-m", "init"]):
                subprocess.run(["git", *args], cwd=root, check=True, capture_output=True)
            for code in (0, 7):
                result = subprocess.run([sys.executable, str(SCRIPT), "--output",
                    str(Path(tmp) / "reports"), "--phase", "warm", "--runs", "2",
                    "--", sys.executable, "-c", f"raise SystemExit({code})"],
                    cwd=root, capture_output=True, text=True)
                summary = json.loads(result.stdout)
                report = json.loads(Path(summary["report"]).read_text())
                self.assertEqual(report["valid"], code == 0)
                self.assertEqual(result.returncode, int(code != 0))
                self.assertEqual(len(report["runs"]), 2 if code == 0 else 1)
                self.assertEqual(report["runs"][0]["exit_code"], code)
                self.assertEqual(report["p95_ms"] is None, code != 0)

if __name__ == "__main__":
    unittest.main()
