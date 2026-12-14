"""Pure CI policy: never wait or merge on missing or stale evidence."""
from agent_resume import SHA

def ci_decision(head, required, runs):
    if not isinstance(head,str) or not SHA.fullmatch(head) or not required:
        raise ValueError("head and required checks are mandatory")
    latest = {}
    for run in runs:
        if run.get("head_sha") != head or run.get("name") not in required:
            continue
        name = run["name"]
        order = (run["id"], run.get("run_attempt",1))
        if name not in latest or order > latest[name][0]:
            latest[name] = (order,run)
    if any(v[1].get("status") == "completed" and v[1].get("conclusion") != "success" for v in latest.values()):
        return "FAILED"
    if any(name not in latest or latest[name][1].get("status") != "completed" for name in required):
        return "WAITING_CI"
    return "VERIFIED"
