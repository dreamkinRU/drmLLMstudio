import subprocess
import tempfile
import unittest
from pathlib import Path
from worktrees import isolated_checkout

class WorktreeTests(unittest.TestCase):
    def test_isolation(self):
        with tempfile.TemporaryDirectory() as root:
            repo = Path(root)
            def git(*args):
                return subprocess.check_output(["git", "-C", root, *args])
            git("init")
            git("config", "user.name", "Test")
            git("config", "user.email", "test@example.invalid")
            (repo / "sample").write_text("original")
            git("add", "sample")
            git("commit", "-m", "initial")
            with self.assertRaisesRegex(RuntimeError, "test failure"):
                with isolated_checkout(repo) as (path, commit):
                    self.assertEqual(commit, git("rev-parse", "HEAD").decode().strip())
                    (path / "sample").write_text("changed")
                    self.assertEqual((repo / "sample").read_text(), "original")
                    raise RuntimeError("test failure")
            self.assertFalse(path.exists())
            self.assertEqual(git("worktree", "list", "--porcelain").count(b"worktree "), 1)
