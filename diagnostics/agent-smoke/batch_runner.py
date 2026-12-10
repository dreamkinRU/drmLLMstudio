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


def run_cycle(operations, checkpoint, persist, budget=10, *, max_attempts=3):
    """Durable round-robin cycle. persist must atomically replace the checkpoint."""
    if not 5 <= budget <= 10 or max_attempts < 1:
        raise ValueError('invalid budget or attempt limit')
    ops = list(operations)
    keys = [op.key for op in ops]
    if len(set(keys)) != len(keys):
        raise ValueError('duplicate operation key')
    state = {'completed': list(checkpoint.get('completed', [])),
             'attempts': dict(checkpoint.get('attempts', {})),
             'cursor': checkpoint.get('cursor', 0),
             'failed': dict(checkpoint.get('failed', {}))}
    if (type(state['cursor']) is not int or state['cursor'] < 0
            or any(type(n) is not int or n < 0 for n in state['attempts'].values())
            or set(state['completed']) & set(state['failed'])):
        raise ValueError('invalid checkpoint state')
    calls = 0
    durable_cursor = state['cursor']
    class CheckpointError(Exception):
        pass
    def save():
        nonlocal calls, durable_cursor
        calls += 1
        try:
            persist({'completed': list(state['completed']),
                     'attempts': dict(state['attempts']),
                     'cursor': state['cursor'], 'failed': dict(state['failed'])})
            durable_cursor = state['cursor']
        except Exception as exc:
            raise CheckpointError('checkpoint persistence failed') from exc
    for _ in ops:
        i = state['cursor'] % len(ops)
        op = ops[i]
        needed = 0 if op.key in state['completed'] else 2 if op.key in state['failed'] else 5
        if calls + needed > budget:
            break
        state['cursor'] = (i + 1) % len(ops)
        if op.key in state['completed']:
            continue
        if op.key in state['failed']:
            # Terminal mutations stay terminal; allow read-only reconciliation.
            calls += 1
            try:
                verified = op.verify()
            except (TimeoutError, ConnectionError, RuntimeError):
                verified = False
            if verified:
                state['completed'].append(op.key)
                del state['failed'][op.key]
            save()
            continue
        reserved = False
        try:
            calls += 1
            verified = op.verify()
            if not verified and state['attempts'].get(op.key, 0) < max_attempts:
                state['attempts'][op.key] = state['attempts'].get(op.key, 0) + 1
                save()
                reserved = True
                calls += 1
                try:
                    op.apply()
                except (TimeoutError, ConnectionError, RuntimeError):
                    pass
                calls += 1
                verified = op.verify()
            if verified:
                state['completed'].append(op.key)
            elif state['attempts'].get(op.key, 0) >= max_attempts:
                state['failed'][op.key] = 'attempt limit reached; mutation unverified'
        except (TimeoutError, ConnectionError, RuntimeError) as exc:
            if not reserved:
                state['attempts'][op.key] = min(max_attempts, state['attempts'].get(op.key, 0) + 1)
            if state['attempts'][op.key] >= max_attempts:
                state['failed'][op.key] = type(exc).__name__
        save()
    # Return the durable cursor, not transient traversal of completed entries.
    state['cursor'] = durable_cursor
    return state, calls
