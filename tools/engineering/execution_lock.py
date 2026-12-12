"""Exclusive process lock for trusted local execution directories."""
from contextlib import contextmanager
import os

@contextmanager
def execution_lock(path):
    with path.open("a+b") as stream:
        if os.name=="posix":
            import fcntl
            fcntl.flock(stream.fileno(),fcntl.LOCK_EX|fcntl.LOCK_NB)
        elif os.name=="nt":
            import msvcrt
            stream.seek(0)
            msvcrt.locking(stream.fileno(),msvcrt.LK_NBLCK,1)
        else:
            raise OSError("unsupported locking platform")
        yield
