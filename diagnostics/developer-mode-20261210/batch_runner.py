"""Bounded, resumable operation runner. Host must invoke next block."""
from dataclasses import dataclass
from typing import Callable

@dataclass(frozen=True)
class Operation:
    key: str
    apply: Callable[[], None]
    verify: Callable[[], bool]

def run_block(operations, completed, persist, budget=10):
    """Reserve one call per operation for verification and one for persistence.
    Callbacks must each use at most one external call.
    Verification must raise on ambiguous state, not return False.
    """
    if not 4 <= budget <= 10:
        raise ValueError("budget must be 4..10")
    done = set(completed)
    calls = 0
    for op in operations:
        if op.key in done:
            continue
        if calls + 4 > budget:
            break
        calls += 1
        if not op.verify():
            calls += 1
            try:
                op.apply()
            except (TimeoutError, ConnectionError):
                # A transport failure does not establish whether the write committed.
                # Reconcile once; never blindly repeat an ambiguous mutation.
                pass
            calls += 1
            if not op.verify():
                raise RuntimeError("unverified mutation: " + op.key)
        done.add(op.key)
        calls += 1
        persist(sorted(done))
    return done, calls
