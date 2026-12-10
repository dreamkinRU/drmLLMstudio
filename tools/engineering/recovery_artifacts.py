"""Integrity evidence for trusted local task output, not authentication."""
import hashlib
from pathlib import Path

def manifest(root):
    root=Path(root)
    if root.is_symlink() or getattr(root,"is_junction",lambda:False)() or not root.is_dir():
        raise ValueError("invalid artifact root")
    files={}
    for path in sorted(root.rglob("*")):
        if path.is_symlink() or getattr(path,"is_junction",lambda:False)():
            raise ValueError("artifact links are not supported")
        if path.is_dir():
            continue
        if not path.is_file():
            raise ValueError("invalid artifact entry")
        with path.open("rb") as stream:
            files[path.relative_to(root).as_posix()]=hashlib.file_digest(stream,"sha256").hexdigest()
    if not files:
        raise ValueError("empty artifact set")
    return files

def verify(root, expected):
    try:
        return isinstance(expected,dict) and bool(expected) and manifest(root)==expected
    except (OSError,ValueError):
        return False
