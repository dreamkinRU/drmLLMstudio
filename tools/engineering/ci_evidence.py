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
    return {"schema":2,"cycle":cycle_metric(attempts, cycle),"attempts":attempts,"jobs":list(jobs.values()),
            "workflow_time":total(attempts,"workflow_seconds"),"job_time":total(list(jobs.values()),"seconds"),
            "retries":sum(a["identity"][1]>1 for a in attempts),
            "cancelled":sum(a["conclusion"]=="cancelled" for a in attempts),
            "candidate_groups":[{"key":k,"jobs":v} for k,v in groups.items() if len(v)>1]}

def cycle_metric(attempts, cycle):
    if not cycle:
        return {"status":"PARTIAL","seconds":None}
    required = set(cycle.get("required_workflows", []))
    histories = {}
    if not cycle.get("started_at"):
        return {"status":"PARTIAL","seconds":None}
    latest = {}
    for a in attempts:
        if a["sha"] != cycle["sha"] or a["workflow_id"] not in required:
            continue
        key = a["workflow_id"]
        run, attempt = a["identity"]
        histories.setdefault(run, set()).add(attempt)
        if key not in latest or a["identity"] > latest[key]["identity"]:
            latest[key] = a
    if not required or set(latest) != required:
        return {"status":"PARTIAL","seconds":None}
    if any(v != set(range(1, max(v)+1)) for v in histories.values()):
        return {"status":"PARTIAL","seconds":None}
    if any(a["conclusion"] != "success" or not a["completed_at"] for a in latest.values()):
        return {"status":"NOT_VERIFIED","seconds":None}
    seconds = duration(cycle["started_at"], max(stamp(a["completed_at"]) for a in latest.values()).isoformat())
    return {"status":"PASS" if seconds is not None else "PARTIAL","seconds":seconds}

if __name__ == "__main__":
    p=argparse.ArgumentParser()
    p.add_argument("input",type=Path)
    a=p.parse_args()
    print(json.dumps(report(json.loads(a.input.read_text(encoding="utf-8"))),indent=2))
