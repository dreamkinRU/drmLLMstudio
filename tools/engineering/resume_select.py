"""Conservative task selection; unknown resource scope blocks concurrency."""
from dataclasses import dataclass

@dataclass(frozen=True)
class Task:
    id: int
    resources: frozenset
    dependencies: frozenset = frozenset()

def overlaps(a, b):
    # Resource identifiers are canonical slash-separated repository paths.
    a, b = a.casefold(), b.casefold()
    return a == b or a.startswith(b + "/") or b.startswith(a + "/")

def valid_scope(resources):
    return bool(resources) and all(isinstance(p,str) and p and "\\" not in p and all(s not in ("", ".", "..") for s in p.split("/")) for p in resources)

def select(tasks, active, verified):
    active = tuple(active)
    occupied = set()
    for task in active:
        if not valid_scope(task.resources) or "*" in task.resources:
            return None
        occupied.update(task.resources)
    active_ids = {t.id for t in active}
    for task in tasks:
        if task.id in active_ids or task.id in verified:
            continue
        if not task.dependencies <= verified or not valid_scope(task.resources):
            continue
        if "*" in task.resources and active:
            continue
        if any(overlaps(a,b) for a in task.resources for b in occupied):
            continue
        return task
    return None
