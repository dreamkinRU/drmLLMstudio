"""Exact-head CI gate and atomic reservation completion."""
from resume_ci import ci_decision
from resume_claim import finish


def complete(backend, owner, task_id, head, required, runs):
    state = ci_decision(head, required, runs)
    if state != "VERIFIED":
        return state
    # One queue CAS stores the verified SHA and terminal state together.
    # A conflict or uncertain remote response must reach the recovery caller.
    finish(backend, owner, task_id, head, {task_id})
    return "VERIFIED"
