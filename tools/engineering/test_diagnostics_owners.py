"""Independent fixture-based tests for diagnostic command ownership."""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from diagnostics_owners import inspect_owners

SCRIPT = Path(__file__).with_name("diagnostics_owners.py")
STATUS = 'export const readStatus = () => invoke<Status>("read_status");\n'
HARDWARE = 'export const readHardware = () => invoke<Hardware>("read_hardware");\n'


class DiagnosticOwnersTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.src = Path(self.temp.name) / "src"
        self.src.mkdir()
        self.write("platform/diagnostics.ts", STATUS + HARDWARE)

    def write(self, name: str, text: str):
        path = self.src / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def test_correct_owner_once_each(self):
        self.assertEqual(inspect_owners(self.src), [])

    def test_string_examples_cannot_replace_real_command(self):
        for quote in ("'", '"', chr(96)):
            inner = '"' if quote == "'" else "'"
            example = f"const text = {quote}invoke({inner}read_status{inner}){quote};"
            with self.subTest(quote=quote):
                self.write("platform/diagnostics.ts", example + HARDWARE)
                self.assertTrue(any("read_status: missing" in e for e in inspect_owners(self.src)))

    def test_escaped_quote_and_comment_do_not_hide_call(self):
        example = r'const text = "example \" // invoke(\"read_hardware\")";'
        self.write("platform/diagnostics.ts", example + "invoke /* note */ ('read_status');" + HARDWARE)
        self.assertEqual(inspect_owners(self.src), [])

    def test_command_prefix_is_not_a_complete_name(self):
        self.write("platform/diagnostics.ts", 'invoke("read_status" + suffix);' + HARDWARE)
        self.assertTrue(any("read_status: missing" in e for e in inspect_owners(self.src)))

    def test_duplicate_in_diagnostics(self):
        self.write("platform/diagnostics.ts", STATUS + STATUS + HARDWARE)
        self.assertTrue(any("read_status: duplicate" in e for e in inspect_owners(self.src)))

    def test_missing_command(self):
        self.write("platform/diagnostics.ts", STATUS)
        self.assertTrue(any("read_hardware: missing" in e for e in inspect_owners(self.src)))

    def test_moved_owner(self):
        self.write("platform/diagnostics.ts", STATUS)
        self.write("chat/other.tsx", HARDWARE)
        self.assertTrue(any("read_hardware: moved to chat/other.tsx" in e for e in inspect_owners(self.src)))

    def test_duplicate_across_files(self):
        self.write("visual/metrics.tsx", STATUS)
        self.assertTrue(any("read_status: duplicate" in e for e in inspect_owners(self.src)))
        self.assertTrue(any("read_status: moved" in e for e in inspect_owners(self.src)))

    def test_ignores_node_modules_non_typescript_and_comments(self):
        self.write("node_modules/dep/copy.ts", STATUS)
        self.write("platform/ignored.js", STATUS)
        self.write("visual/comment.tsx", '// invoke("read_status")\n/* invoke("read_hardware") */\n')
        self.assertEqual(inspect_owners(self.src), [])

    def test_cli_fails_with_explanatory_message(self):
        self.write("platform/diagnostics.ts", STATUS)
        run = subprocess.run([sys.executable, str(SCRIPT), str(self.src)], capture_output=True, text=True)
        self.assertEqual(run.returncode, 1)
        self.assertIn("read_hardware: missing", run.stderr)

    def test_cli_passes(self):
        run = subprocess.run([sys.executable, str(SCRIPT), str(self.src)], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("PASS", run.stdout)

    def test_missing_src_directory(self):
        errors = inspect_owners(self.src / "nonexistent")
        self.assertTrue(any("does not exist" in e for e in errors))


if __name__ == "__main__":
    unittest.main()
