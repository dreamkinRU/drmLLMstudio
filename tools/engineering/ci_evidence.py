"""Versioned CI evidence; never export raw logs."""
import argparse
import hashlib
import json
import re
from pathlib import Path
from testing_report import duration, stamp

PATTERNS = [
    ("dependencies", r"lock file .*needs to be updated|failed to select a version|failed to get .* as a dependency"),
    ("formatting", r"diff in .*\.rs:|rustfmt.*failed"),
    ("compilation", r"error\[E\d+\]|could not compile|linking with .* failed"),
    ("tests", r"test result: FAILED|assertion .*failed"),
    ("infrastructure", r"UnicodeDecodeError|connection timed out|could not resolve host|runner lost"),
    ("publication", r"non-fast-forward|expected.sha.*mismatch|pull request is closed"),
]

def classify(job, logs):
    failed = sorted((s for s in job.get("steps", []) if s.get("conclusion") == "failure"), key=lambda s:s["number"])
    if not failed:
        return {"category":"UNKNOWN", "coverage":"PARTIAL"}
    step = failed[0]["number"]
    log = logs.get(str(step))
    if not isinstance(log, str):
        return {"step":step,"category":"UNKNOWN","coverage":"PARTIAL"}
    matches = [(m.start(), category, m.group(0)) for category, pattern in PATTERNS for m in re.finditer(pattern, log, re.I)]
    if not matches:
        return {"step":step,"category":"UNKNOWN","coverage":"PARTIAL"}
    _, category, signature = min(matches)
    return {"step":step,"category":category,"coverage":"PARTIAL",
            "signature":hashlib.sha256(signature.lower().encode()).hexdigest()}

SCOPE_ROUTE_JOBS = {"Scope / Route", "Scope / Fast route", "Scope / Production route"}
FULL_ROUTE_JOBS = {"Core / Windows", "engineering", "browser", "desktop"}


def evidence_route(records):
    jobs = [job for record in records for job in record.get("jobs", [])]
    scope_success = any(job.get("name") in SCOPE_ROUTE_JOBS and job.get("conclusion") == "success" for job in jobs)
    full_active = any(job.get("name") in FULL_ROUTE_JOBS and job.get("conclusion") != "skipped" for job in jobs)
    return "lightweight" if scope_success and not full_active else "full"


def report(records, cycle=None):
    unique = {}
    for record in records:
        run = record["run"]
        key = (run["id"], run["run_attempt"])
        if key in unique and unique[key] != record:
            raise ValueError("conflicting duplicate attempt")
        unique[key] = record
    jobs, attempts = {}, []
    groups = {}
    for key, record in unique.items():
        run = record["run"]
        ends = []
        for job in record["jobs"]:
            identity = (*key, job["id"])
            if identity in jobs:
                raise ValueError("duplicate job")
            seconds = duration(job.get("started_at"), job.get("completed_at"))
            evidence = classify(job, record.get("logs", {}).get(str(job["id"]), {})) if job.get("conclusion") == "failure" else {}
            jobs[identity] = {"identity":identity,"seconds":seconds,"conclusion":job.get("conclusion"),"evidence":evidence}
            ends.append(stamp(job.get("completed_at")))
            if evidence.get("signature") and record.get("environment"):
                group = (run["head_sha"], record["environment"], evidence["category"], evidence["signature"])
                groups.setdefault(group, []).append(identity)
        end = max(ends).isoformat() if ends and all(ends) and run.get("status") == "completed" else None
        attempts.append({"identity":key,"sha":run["head_sha"],"conclusion":run.get("conclusion"),
                         "completed_at":end,"workflow_id":run.get("workflow_id"),"workflow_seconds":duration(run.get("run_started_at"),end),
                         "elapsed_seconds":duration(run.get("created_at"),end) if key[1]==1 else None})
    def total(rows, field):
        values = [r[field] for r in rows]
        return {"known_seconds":sum(v for v in values if v is not None),"known":sum(v is not None for v in values),"total":len(values)}
    result = {"schema":2,"cycle":cycle_metric(attempts, cycle),"gates":gate_coverage([a for a in attempts if cycle and a["sha"] == cycle.get("sha")]),"attempts":attempts,"jobs":list(jobs.values()),
            "workflow_time":total(attempts,"workflow_seconds"),"job_time":total(list(jobs.values()),"seconds"),
            "retries":sum(a["identity"][1]>1 for a in attempts),
            "cancelled":sum(a["conclusion"]=="cancelled" for a in attempts),
            "candidate_groups":[{"key":k,"jobs":v} for k,v in groups.items() if len(v)>1]}
    route = evidence_route(records)
    result["route"] = route
    if route == "lightweight":
        result["gates"]["status"] = "NOT_APPLICABLE"
        result["gates"]["verified"] = 0
        result["gates"]["gates"] = [dict(gate, status="NOT_APPLICABLE") for gate in result["gates"]["gates"]]
        result["cycle"] = dict(result["cycle"], status="NOT_APPLICABLE", seconds=None)
    return result

def cycle_metric(attempts, cycle):
    partial = {"status":"PARTIAL","seconds":None}
    if not cycle or not stamp(cycle.get("started_at")):
        return partial
    required = cycle.get("required_workflows", [])
    if not required or len(set(required)) != len(required):
        return partial
    relevant = [a for a in attempts if a["sha"] == cycle["sha"]]
    coverage = gate_coverage(relevant, {i: str(i) for i in required})
    if coverage["status"] != "PASS":
        return {"status":coverage["status"],"seconds":None}
    selected = {(g["run_id"], g["attempt"]) for g in coverage["gates"]}
    ends = [stamp(a["completed_at"]) for a in relevant if a["identity"] in selected]
    if len(ends) != len(required) or not all(ends):
        return partial
    if any(end < stamp(cycle["started_at"]) for end in ends):
        return partial
    seconds = duration(cycle["started_at"], max(ends).isoformat())
    return {"status":"PASS","seconds":seconds}



REQUIRED_GATES = {
    446371515: "production",
    446306503: "fast",
}

def gate_coverage(attempts, required=None):
    """Report actual gate outcomes without treating partial evidence as PASS."""
    required = REQUIRED_GATES if required is None else required
    if not required:
        raise ValueError("empty gate profile")
    gates = []
    for workflow_id, name in required.items():
        records = [a for a in attempts if a["workflow_id"] == workflow_id]
        histories = {}
        for record in records:
            run_id, attempt_number = record["identity"]
            histories.setdefault(run_id, set()).add(attempt_number)
        complete = bool(records) and all(
            numbers == set(range(1, max(numbers) + 1))
            for numbers in histories.values()
        )
        latest = max(records, key=lambda a: a["identity"]) if records else None
        if not complete or latest is None:
            status = "PARTIAL"
        elif latest["conclusion"] == "success" and stamp(latest["completed_at"]):
            status = "PASS"
        elif latest["conclusion"] in ("failure", "cancelled", "timed_out", "action_required"):
            status = "NOT_VERIFIED"
        else:
            status = "PARTIAL"
        gates.append({"workflow_id": workflow_id, "name": name, "status": status,
                      "run_id": latest["identity"][0] if latest else None,
                      "attempt": latest["identity"][1] if latest else None})
    return {"status": "NOT_VERIFIED" if any(g["status"] == "NOT_VERIFIED" for g in gates)
            else "PASS" if all(g["status"] == "PASS" for g in gates) else "PARTIAL",
            "verified": sum(g["status"] == "PASS" for g in gates),
            "required": len(gates), "gates": gates}

if __name__ == "__main__":
    p=argparse.ArgumentParser()
    p.add_argument("input",type=Path)
    a=p.parse_args()
    print(json.dumps(report(json.loads(a.input.read_text(encoding="utf-8"))),indent=2))
