"""Testing report v1: offline normalization of GitHub jobs API exports."""
import argparse
from datetime import datetime
import json
import math
from pathlib import Path

def stamp(value):
    if not isinstance(value, str):
        return None
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
        return parsed if parsed.tzinfo is not None else None
    except ValueError:
        return None

def duration(start, end):
    a, b = stamp(start), stamp(end)
    return (b-a).total_seconds() if a and b and b >= a else None

def normalize(run, jobs, environment, mode, workload):
    if mode not in ("baseline", "optimized"):
        raise ValueError("invalid mode")
    stages = []
    for job in jobs:
        stages.append({"id": str(job["id"]), "name": job["name"],
            "started_at": job.get("started_at"), "completed_at": job.get("completed_at"),
            "seconds": duration(job.get("started_at"), job.get("completed_at")),
            "queue_seconds": duration(job.get("created_at"), job.get("started_at")),
            "conclusion": job.get("conclusion"),
            "steps": [{"name": s["name"], "number": s["number"],
                       "started_at": s.get("started_at"), "completed_at": s.get("completed_at"),
                       "seconds": duration(s.get("started_at"), s.get("completed_at")),
                       "conclusion": s.get("conclusion")} for s in job.get("steps", [])]})
    ends = [stamp(j.get("completed_at")) for j in jobs]
    start = stamp(run.get("run_started_at") or (run.get("created_at") if run.get("run_attempt", 1) == 1 else None))
    created = stamp(run.get("created_at")) if run.get("run_attempt",1)==1 else None
    queue = (start-created).total_seconds() if created and start and start>=created else None
    wall = (max(ends)-start).total_seconds() if start and ends and all(ends) and max(ends)>=start else None
    return {"schema": 1, "source": "github", "commit": run["head_sha"],
            "run_id": run["id"], "attempt": run.get("run_attempt", 1),
            "environment": environment, "workload": workload, "mode": mode,
            "started_at": start.isoformat() if start else None, "wall_seconds": wall,
            "queue_seconds": queue, "elapsed_seconds": wall+queue if wall is not None and queue is not None else None, "conclusion": run.get("conclusion"), "jobs": stages}

def compare(baseline, optimized):
    for key in ("schema", "source", "commit", "environment", "workload"):
        if baseline[key] != optimized[key]:
            raise ValueError("incomparable " + key)
    if baseline["mode"] != "baseline" or optimized["mode"] != "optimized":
        raise ValueError("incorrect modes")
    if baseline["conclusion"] != "success" or optimized["conclusion"] != "success":
        raise ValueError("successful runs required")
    a, b = baseline["wall_seconds"], optimized["wall_seconds"]
    if not all(type(v) in (int, float) and math.isfinite(v) and v > 0 for v in (a,b)):
        raise ValueError("missing positive durations")
    return {"schema": 1, "baseline": baseline, "optimized": optimized,
            "saved_seconds": a-b, "speedup": a/b, "saving_percent": 100*(1-b/a)}

def markdown(report):
    return ("## Testing performance (paired runs)\n\n"
            "| Baseline | Optimized | Saved | Speedup |\n|---:|---:|---:|---:|\n"
            f"| {report['baseline']['wall_seconds']:.1f}s | {report['optimized']['wall_seconds']:.1f}s | "
            f"{report['saved_seconds']:.1f}s | {report['speedup']:.2f}x |\n")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("optimized", type=Path)
    parser.add_argument("--markdown", action="store_true")
    args = parser.parse_args()
    result = compare(json.loads(args.baseline.read_text()), json.loads(args.optimized.read_text()))
    print(markdown(result) if args.markdown else json.dumps(result, indent=2))

if __name__ == "__main__":
    main()
