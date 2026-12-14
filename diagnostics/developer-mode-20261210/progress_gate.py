"""Independent progress gate for bounded execution cycles."""
from dataclasses import dataclass

@dataclass(frozen=True)
class Cycle:
    pending: tuple
    attempted: tuple
    completed: tuple
    blocked: tuple
    stalled_cycles: int = 0

def next_action(cycle, max_stalled_cycles=3):
    if max_stalled_cycles < 1 or cycle.stalled_cycles < 0:
        raise ValueError('invalid restart budget')
    pending = set(cycle.pending) - set(cycle.completed)
    if not pending:
        return "complete", None
    for task in cycle.pending:
        if task in pending and task not in cycle.blocked and task not in cycle.attempted:
            return "execute", task
    if pending - set(cycle.blocked):
        if cycle.stalled_cycles >= max_stalled_cycles:
            return "report_stalled", None
        return "restart_cycle", None
    return "report_blocked", None


def advance_cycle(cycle, completed):
    """Reset attempts for a new cycle; count only verified progress."""
    from dataclasses import replace
    old = set(cycle.completed)
    new = set(completed)
    if not old <= new or not new <= set(cycle.pending):
        raise ValueError("invalid completion checkpoint")
    return replace(cycle, attempted=(), completed=tuple(sorted(new)),
                   stalled_cycles=0 if new != old else cycle.stalled_cycles + 1)
