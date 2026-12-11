"""Offline evidence review; deliberately does not release quarantine."""
from pathlib import Path
from execution_journal import identity
from orchestrator import read_published_report
from supervisor_evidence import verify_terminal
from supervisor_inspect import inspect_pending
from execution_lock import execution_lock


def review_pending(output, plan):
    root = Path(output).resolve(strict=True)
    with execution_lock(root / '.supervisor-owner.lock'):
        return _review_pending(root, plan)


def _review_pending(output, plan):
    state = inspect_pending(output)
    if state["status"] != "recovery_required":
        raise ValueError("no reviewable pending execution")
    evidence = state["admission_evidence"]
    if not isinstance(evidence, dict) or evidence != identity(plan, evidence.get("revision")):
        raise ValueError("approved plan evidence mismatch")
    if len(state["plans"]) != 1:
        raise ValueError("expected exactly one plan directory")
    dest = Path(output).resolve() / ("execution-" + state["execution_id"]) / state["plans"][0]["directory"]
    report = read_published_report(dest)
    if report.get("commit") != evidence["revision"]:
        raise ValueError("approved revision mismatch")
    verify_terminal(plan, dict(report, recovery_directory=str(dest)))
    return {"status": "verified_evidence", "execution_id": state["execution_id"],
            "quarantine_released": False}
