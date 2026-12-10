"""Integrity evidence for trusted local task output, not authentication."""
import hashlib
import os
import stat
from pathlib import Path

def manifest(root):
    root=Path(root)
    if root.is_symlink() or getattr(root,"is_junction",lambda:False)() or not root.is_dir():
        raise ValueError("invalid artifact root")
    directories={root:root.lstat()}
    files={}
    entries=sorted(root.rglob("*"))
    for path in entries:
        if path.is_symlink() or getattr(path,"is_junction",lambda:False)():
            raise ValueError("artifact links are not supported")
        if path.is_dir():
            directories[path]=path.lstat()
            continue
        if not path.is_file():
            raise ValueError("invalid artifact entry")
        before=path.lstat()
        flags=os.O_RDONLY | getattr(os,"O_BINARY",0) | getattr(os,"O_NOFOLLOW",0) | getattr(os,"O_NONBLOCK",0)
        with os.fdopen(os.open(path,flags),"rb") as stream:
            opened=os.fstat(stream.fileno())
            if not stat.S_ISREG(opened.st_mode) or not os.path.samestat(before,opened):
                raise ValueError("artifact changed before hashing")
            digest=hashlib.file_digest(stream,"sha256").hexdigest()
            after=os.fstat(stream.fileno())
            if (opened.st_size,opened.st_mtime_ns,opened.st_ctime_ns)!=(after.st_size,after.st_mtime_ns,after.st_ctime_ns) or not os.path.samestat(after,path.lstat()):
                raise ValueError("artifact changed during hashing")
            files[path.relative_to(root).as_posix()]=digest
    if sorted(root.rglob("*")) != entries:
        raise ValueError("artifact directory changed during hashing")
    for directory,before in directories.items():
        after=directory.lstat()
        if not stat.S_ISDIR(after.st_mode) or not os.path.samestat(before,after) or before.st_mtime_ns!=after.st_mtime_ns or before.st_ctime_ns!=after.st_ctime_ns:
            raise ValueError("artifact directory changed during hashing")
    if not files:
        raise ValueError("empty artifact set")
    return files

def verify(root, expected):
    try:
        return isinstance(expected,dict) and bool(expected) and manifest(root)==expected
    except (OSError,ValueError):
        return False
