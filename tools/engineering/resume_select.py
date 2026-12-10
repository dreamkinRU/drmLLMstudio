"""Conservative task selection; unknown resource scope blocks concurrency."""
from dataclasses import dataclass

@dataclass(frozen=True)
class Task:
    id: int
    resources: frozenset
    dependencies: frozenset = frozenset()

def select(tasks, active, verified):
    active = tuple(active)
    occupied = set()
    for task in active:
        if not task.resources or "*" in task.resources:
            return None
        occupied.update(task.resources)
    active_ids = {t.id for t in active}
    for task in tasks:
        if task.id in active_ids or task.id in verified:
            continue
        if not task.dependencies <= verified or not task.resources:
            continue
        if "*" in task.resources and active:
            continue
        if task.resources & occupied:
            continue
        return task
    return None
