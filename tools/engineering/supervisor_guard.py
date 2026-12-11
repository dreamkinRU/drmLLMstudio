"""Trusted local output guard; legacy markers require offline review."""
from pathlib import Path
from process_supervisor import UncertainExecution
from supervisor_state import Ledger
from execution_lock import execution_lock


def guarded_execute(output, execute, *, bind_id=False, evidence=None):
    try:
        root = Path(output).resolve()
        root.mkdir(parents=True, exist_ok=True)
        with execution_lock(root / '.supervisor-owner.lock'):
            if (root / ".supervisor-pending").exists():
                raise UncertainExecution("legacy execution requires recovery review")
            ledger = Ledger(root)
            execution_id = ledger.begin(evidence=evidence)
            result = execute(execution_id) if bind_id else execute()
            if bind_id:
                if not isinstance(result, dict):
                    raise UncertainExecution("invalid execution result")
                directory = result.get("recovery_directory")
                if directory is not None:
                    expected = (root / ("execution-" + execution_id)).resolve(strict=True)
                    actual = Path(directory).resolve(strict=True)
                    if expected.parent != root or actual.parent != expected or not actual.is_dir():
                        raise UncertainExecution("execution artifact identity mismatch")
                elif result.get("status") != "cancelled":
                    raise UncertainExecution("execution result lacks recovery directory")
                result = dict(result, execution_id=execution_id)
            ledger.confirm(execution_id)
            return result
    except UncertainExecution:
        raise
    except Exception as exc:
        raise UncertainExecution("execution ledger requires recovery review") from exc
