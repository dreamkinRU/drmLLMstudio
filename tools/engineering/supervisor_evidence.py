"""Verify terminal evidence against the approved plan on trusted local storage."""
import json
from pathlib import Path
from execution_journal import identity, validate_result
from execution_recovery import recover
from orchestrator import read_published_report


def verify_terminal(plan, result):
    dest = Path(result["recovery_directory"])
    report = read_published_report(dest)
    expected = {k: v for k, v in result.items() if k != "recovery_directory"}
    if report != expected:
        raise ValueError("returned result differs from published report")
    revision = report["commit"]
    recover(dest, plan, revision)
    raw = (dest / "execution-transactions.jsonl").read_bytes()
    if not raw.endswith(b"\n"):
        raise ValueError("incomplete terminal journal")
    rows = [json.loads(line) for line in raw.splitlines()]
    if not rows or rows[0] != identity(plan, revision):
        raise ValueError("terminal journal identity mismatch")
    tasks = report["tasks"]
    if set(tasks) != {node["id"] for node in plan["tasks"]}:
        raise ValueError("terminal report task coverage mismatch")
    if len(rows) != len(tasks) + 1 or {row["task"] for row in rows[1:]} != set(tasks):
        raise ValueError("terminal journal task coverage mismatch")
    for row in rows[1:]:
        validate_result(row["result"])
        reported = {k: v for k, v in tasks[row["task"]].items() if k != "resource_outcome"}
        if reported != row["result"]:
            raise ValueError("terminal task result mismatch")
