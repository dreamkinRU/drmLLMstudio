"""Bounded runner with explicit independent-operation failure reporting."""
from dataclasses import dataclass
from typing import Callable

@dataclass(frozen=True)
class Operation:
    key: str
    apply: Callable[[], None]
    verify: Callable[[], bool]

def run_block(operations, completed, persist, budget=10, *, on_failure=None):
    if not 4 <= budget <= 10:
        raise ValueError("budget must be 4..10")
    done = set(completed)
    calls = 0
    for op in operations:
        if op.key in done:
            continue
        if calls + 4 > budget:
            break
        try:
            calls += 1
            if not op.verify():
                calls += 1
                try:
                    op.apply()
                except (TimeoutError, ConnectionError):
                    pass
                calls += 1
                if not op.verify():
                    raise RuntimeError("unverified mutation: " + op.key)
        except (TimeoutError, ConnectionError, RuntimeError) as exc:
            if on_failure is None:
                raise
            on_failure(op.key, exc)
            continue
        candidate = done | {op.key}
        calls += 1
        persist(sorted(candidate))
        done = candidate
    return done, calls
