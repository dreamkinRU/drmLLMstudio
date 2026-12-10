"""One bounded decision cycle, without external task execution."""
from dataclasses import dataclass
from resume_ci import ci_decision
from resume_select import select
from resume_recovery import recover
from resume_telemetry import observed_cycle

@dataclass(frozen=True)
class Cycle:
    status: str
    next_task: int | None
    detail: str
    revision: int | None = None

def cycle(backend, verify, tasks, active, verified, checks, emit=None):
    run = lambda: _cycle(backend, verify, tasks, active, verified, checks)
    return run() if emit is None else observed_cycle(run, emit)

def _cycle(backend, verify, tasks, active, verified, checks):
    decision = recover(backend, verify)
    if decision.status != "READY":
        return Cycle(decision.status,None,decision.next_action)
    active = tuple(active)
    verified = set(verified)
    waiting = []
    for task in active:
        if task.id not in checks:
            waiting.append(task)
            continue
        head, required, runs = checks[task.id]
        state = ci_decision(head,required,runs)
        if state == "FAILED":
            return Cycle("FAILED",task.id,"repair exact-head CI")
        if state == "VERIFIED":
            verified.add(task.id)
        else:
            waiting.append(task)
    chosen = select(tasks,waiting,verified)
    return Cycle("READY" if chosen else "WAITING_CI" if waiting else "IDLE",
                 chosen.id if chosen else None,decision.next_action)


def reservation_cycle(journal_backend, verify, queue_backend, verified, checks):
    """Derive a dispatchable decision from one authoritative queue snapshot."""
    from resume_claim import _read
    data, _, tasks, by_id = _read(queue_backend)
    active = [by_id[key] for key in data["claims"]]
    durable = {int(key) for key in data.get("completed", {})}
    verified = (set(verified) - {task.id for task in tasks}) | durable
    result = cycle(journal_backend, verify, tasks, active, verified, checks)
    return Cycle(result.status, result.next_task, result.detail, data.get("revision", 0))
