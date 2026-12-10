"""Bridge decision and reservation; a decision alone grants no ownership."""
from resume_cycle import Cycle
from resume_claim import claim

def dispatch(decision, backend, owner, verified, expected_revision=None):
    if decision.status != "READY" or decision.next_task is None:
        return decision
    task = claim(backend, owner, verified, allowed={decision.next_task},
                 expected_revision=expected_revision)
    if task is None:
        return Cycle("RETRY",None,"queue changed; recompute decision")
    if task.id != decision.next_task:
        return Cycle("RETRY",None,"existing reservation; reconcile owner state")
    return Cycle("RESERVED",task.id,decision.detail)
