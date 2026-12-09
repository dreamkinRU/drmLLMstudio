"""Disposable Git checkout for trusted local tasks; not a security sandbox."""
from contextlib import contextmanager
from pathlib import Path
import subprocess
import tempfile

@contextmanager
def isolated_checkout(repo, revision="HEAD"):
    repo = Path(repo).resolve()
    def git(*args):
        return subprocess.check_output(["git", "-C", str(repo), *args])
    commit = git("rev-parse", "--verify", "--end-of-options", revision + "^{commit}").decode().strip()
    with tempfile.TemporaryDirectory(prefix="drm-worktree-") as directory:
        path = Path(directory) / "checkout"
        git("worktree", "add", "--detach", str(path), commit)
        try:
            yield path, commit
        finally:
            git("worktree", "remove", "--force", str(path))
