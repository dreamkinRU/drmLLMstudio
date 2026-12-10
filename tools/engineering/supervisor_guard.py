"""Trusted local output guard; legacy markers require offline review."""
from pathlib import Path
from process_supervisor import UncertainExecution
from supervisor_state import Ledger


def guarded_execute(output, execute):
    try:
        root = Path(output).resolve()
        root.mkdir(parents=True, exist_ok=True)
        if (root / ".supervisor-pending").exists():
            raise UncertainExecution("legacy execution requires recovery review")
        ledger = Ledger(root)
        execution_id = ledger.begin()
        result = execute()
        ledger.confirm(execution_id)
        return result
    except UncertainExecution:
        raise
    except Exception as exc:
        raise UncertainExecution("execution ledger requires recovery review") from exc
