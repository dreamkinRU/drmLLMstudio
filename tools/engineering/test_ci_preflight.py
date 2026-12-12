import importlib.util
from pathlib import Path
import subprocess
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("preflight", Path(__file__).resolve().parents[2] / ".github/ci/preflight.py")
preflight = importlib.util.module_from_spec(spec)
spec.loader.exec_module(preflight)

class PreflightTests(unittest.TestCase):
    def test_explicit_sha_cli_is_declared(self):
        from pathlib import Path
        content = (Path(__file__).resolve().parents[2] / ".github/ci/preflight.py").read_text(encoding="utf-8")
        self.assertIn('p.add_argument("--expected-sha"', content)
        self.assertIn('a.expected_sha if a.expected_sha is not None else os.environ.get("GITHUB_SHA")', content)

    def test_fail_closed(self):
        with tempfile.TemporaryDirectory() as directory:
            manifest = Path(directory) / "Cargo.toml"
            manifest.touch()
            manifest.with_name("Cargo.lock").touch()
            for failure in ("sha", "fmt", "metadata", None):
                calls = []
                def run(args, encoding):
                    self.assertEqual(encoding, "utf-8")
                    calls.append(args)
                    if args[0] == "git":
                        return "wrong" if failure == "sha" else "expected"
                    if args[-1] == "--version":
                        return args[0] + " 1.85.0 test"
                    if failure and failure in args:
                        raise subprocess.CalledProcessError(1, args)
                    return ""
                if failure:
                    if failure == "sha":
                        with self.assertRaisesRegex(ValueError, "actual='wrong'"):
                            preflight.check("expected", str(manifest), "1.85.0", run)
                    else:
                        with self.assertRaises((ValueError, subprocess.CalledProcessError)):
                            preflight.check("expected", str(manifest), "1.85.0", run)
                    if failure in ("sha", "fmt"):
                        self.assertFalse(any("metadata" in c for c in calls))
                else:
                    preflight.check("expected", str(manifest), "1.85.0", run)
            manifest.with_name("Cargo.lock").unlink()
            with self.assertRaises(ValueError):
                preflight.check("expected", str(manifest), "1.85.0", run)
