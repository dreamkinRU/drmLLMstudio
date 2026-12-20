"""Integration tests for the scope reporter, using an isolated Git repository."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from desktop_diff import changed_paths

SCRIPT = Path(__file__).with_name("desktop_diff.py")


class DesktopDiffTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.git("init", "-q")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.invalid")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, stderr=subprocess.PIPE).decode().strip()

    def put(self, name, data="data"):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(data, encoding="utf-8")

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-qm", "snapshot")
        return self.git("rev-parse", "HEAD")

    def report(self, base, head):
        result = subprocess.run([sys.executable, str(SCRIPT), base, head], cwd=self.root,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)["paths"]

    def test_move_preserves_old_path_and_spaces(self):
        self.put("old name.txt", "the same content")
        base = self.commit()
        (self.root / "old name.txt").rename(self.root / "new name.txt")
        head = self.commit()
        self.assertEqual(self.report(base, head), [
            {"path": "new name.txt", "deleted": False},
            {"path": "old name.txt", "deleted": True},
        ])

    def test_deletion_and_empty_diff(self):
        self.put("dir/удалить me.txt")
        base = self.commit()
        self.assertEqual(self.report(base, base), [])
        (self.root / "dir/удалить me.txt").unlink()
        head = self.commit()
        self.assertEqual(self.report(base, head), [
            {"path": "dir/удалить me.txt", "deleted": True}
        ])

    def test_nul_safe_path_with_newline(self):
        self.put("name with\nnewline.txt")
        base = self.commit()
        self.put("name with\nnewline.txt", "changed")
        head = self.commit()
        self.assertEqual(self.report(base, head), [
            {"path": "name with\nnewline.txt", "deleted": False}
        ])

    def test_rejects_short_or_invalid_sha_without_git(self):
        self.put("file")
        base = self.commit()
        for invalid in ("HEAD", base[:7], "z" * 40, "", "0" * 39):
            with self.subTest(invalid=invalid):
                result = subprocess.run([sys.executable, str(SCRIPT), invalid, base], cwd=self.root,
                                        capture_output=True, text=True)
                self.assertEqual(result.returncode, 2)
                self.assertFalse(result.stdout)

    def test_nonexistent_full_sha_fails(self):
        self.put("file")
        base = self.commit()
        result = subprocess.run([sys.executable, str(SCRIPT), "0" * 40, base], cwd=self.root,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertFalse(result.stdout)


if __name__ == "__main__":
    unittest.main()
