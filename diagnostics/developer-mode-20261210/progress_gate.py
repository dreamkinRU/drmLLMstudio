"""Independent progress gate for bounded execution cycles."""
from dataclasses import dataclass

@dataclass(frozen=True)
class Cycle:
    pending: tuple
    attempted: tuple
    completed: tuple
    blocked: tuple

def next_action(cycle):
    pending = set(cycle.pending) - set(cycle.completed)
    if not pending:
        return "complete", None
    for task in cycle.pending:
        if task in pending and task not in cycle.blocked and task not in cycle.attempted:
            return "execute", task
    if pending - set(cycle.blocked):
        return "restart_cycle", None
    return "report_blocked", None
