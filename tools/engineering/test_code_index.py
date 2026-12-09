import sqlite3
import subprocess
import tempfile
import unittest
from pathlib import Path
from code_index import refresh, search

class IndexTests(unittest.TestCase):
    def test_refresh(self):
        with tempfile.TemporaryDirectory() as root, sqlite3.connect(":memory:") as db:
            def git(*args):
                subprocess.run(["git", "-C", root, *args], check=True, capture_output=True)
            git("init")
            git("config", "user.name", "Test")
            git("config", "user.email", "test@example.invalid")
            path = Path(root) / "sample.rs"
            path.write_text("fn uniquealpha() {}")
            git("add", ".")
            git("commit", "-m", "first")
            refresh(db, root)
            self.assertEqual(search(db, "uniquealpha")[0][0], "sample.rs")
            path.write_text("fn uniquebeta() {}")
            git("commit", "-am", "second")
            refresh(db, root)
            self.assertEqual(search(db, "uniquealpha"), [])
            self.assertEqual(len(search(db, "uniquebeta")), 1)
            git("rm", "sample.rs")
            git("commit", "-m", "delete")
            refresh(db, root)
            self.assertEqual(search(db, "uniquebeta"), [])
