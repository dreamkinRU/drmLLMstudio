"""Bridge decision and reservation; a decision alone grants no ownership."""
from resume_cycle import Cycle
from resume_claim import claim

def dispatch(decision, backend, owner, verified, expected_revision=None):
    if decision.status != "READY" or decision.next_task is None:
        return decision
    revision = decision.revision if expected_revision is None else expected_revision
    if type(revision) is not int or revision < 0:
        return Cycle("RETRY",None,"queue revision required")
    if decision.revision is not None and revision != decision.revision:
        return Cycle("RETRY",None,"decision revision mismatch")
    task = claim(backend, owner, verified, allowed={decision.next_task},
                 expected_revision=revision)
    if task is None:
        return Cycle("RETRY",None,"queue changed; recompute decision")
    if task.id != decision.next_task:
        return Cycle("RETRY",None,"existing reservation; reconcile owner state")
    return Cycle("RESERVED",task.id,decision.detail)
