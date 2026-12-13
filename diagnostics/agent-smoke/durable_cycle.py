"""Explicit, single-writer diagnostic execution entry point."""
from contextlib import contextmanager
from pathlib import Path
import os
from batch_runner import run_cycle
from checkpoint_store import CheckpointStore

@contextmanager
def exclusive_checkpoint(path):
    """Fail closed on contention; OS releases the lock on process exit."""
    lock_path = Path(str(Path(path).resolve()) + ".lock")
    with lock_path.open("a+b") as lock:
        if os.name == "posix":
            import fcntl
            fcntl.flock(lock.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        elif os.name == "nt":
            import msvcrt
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            raise RuntimeError("unsupported checkpoint locking platform")
        yield

def execute_cycle(operations, checkpoint_path, budget=10, *, max_attempts=3):
    """Run one bounded cycle; resume from the same path on the next invocation."""
    store = CheckpointStore(checkpoint_path)
    with exclusive_checkpoint(checkpoint_path):
        return run_cycle(operations, store.load(), store.save, budget,
                         max_attempts=max_attempts)
