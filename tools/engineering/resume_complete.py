"""Completion gate for owned reservations."""
from resume_ci import ci_decision
from resume_claim import release

def complete(backend, owner, task_id, head, required, runs):
    state = ci_decision(head, required, runs)
    if state != "VERIFIED":
        return state
    release(backend, owner, task_id, {task_id})
    return "VERIFIED"
