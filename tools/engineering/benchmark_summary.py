"""Compare two successful steps from the same benchmark job."""
import argparse
import json
from pathlib import Path

def summarize(report):
    pairs = []
    for job in report["jobs"]:
        steps = {s["name"]: s for s in job["steps"]}
        a = steps.get("Baseline - fresh target")
        b = steps.get("Optimized - reuse target")
        if a is None or b is None:
            continue
        if any(s["conclusion"] != "success" or s["seconds"] is None or s["seconds"] <= 0 for s in (a,b)):
            raise ValueError("successful positive step timings required")
        x,y = a["seconds"],b["seconds"]
        pairs.append({"job_id":job["id"],"baseline_seconds":x,"optimized_seconds":y,
                      "saved_seconds":x-y,"speedup":x/y})
    if len(pairs)!=1:
        raise ValueError("expected exactly one benchmark pair")
    return {"schema":1,"kind":"sequential-cold-warm","run_id":report["run_id"],
            "commit":report["commit"],"attempt":report["attempt"],**pairs[0]}

def main():
    p=argparse.ArgumentParser()
    p.add_argument("report",type=Path)
    a=p.parse_args()
    print(json.dumps(summarize(json.loads(a.report.read_text(encoding="utf-8"))),indent=2))

if __name__=="__main__":
    main()
