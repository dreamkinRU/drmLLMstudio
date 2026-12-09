"""Compare uniquely named stages in compatible normalized reports."""
import argparse
import json
import math
from pathlib import Path
from testing_report import compare

def index(rows, key):
    result = {}
    for row in rows:
        k = key(row)
        if k in result:
            raise ValueError("ambiguous stage identity: " + str(k))
        result[k] = row
    return result

def pair(a, b):
    x = a.get("seconds") if a else None
    y = b.get("seconds") if b else None
    comparable = (a is not None and b is not None
                  and a.get("conclusion") == b.get("conclusion") == "success"
                  and all(isinstance(v, (int, float)) and not isinstance(v, bool)
                          and math.isfinite(v) and v > 0 for v in (x, y)))
    return {"baseline_seconds": x, "optimized_seconds": y,
            "speedup": x/y if comparable else None,
            "saved_seconds": x-y if comparable else None,
            "status": "paired" if comparable else "unavailable"}

def stages(baseline, optimized):
    compare(baseline, optimized)
    a = index(baseline["jobs"], lambda j: j["name"])
    b = index(optimized["jobs"], lambda j: j["name"])
    jobs = []
    for name in sorted(a.keys() | b.keys()):
        left, right = a.get(name), b.get(name)
        sa = index(left["steps"] if left else [], lambda s: (s["number"], s["name"]))
        sb = index(right["steps"] if right else [], lambda s: (s["number"], s["name"]))
        jobs.append({"name": name, **pair(left, right),
                     "steps": [{"number": k[0], "name": k[1], **pair(sa.get(k), sb.get(k))}
                               for k in sorted(sa.keys() | sb.keys())]})
    return {"schema": 1, "commit": baseline["commit"], "jobs": jobs,
            "warning": "Matching labels do not establish equivalent workload or environment. Parallel durations are not additive."}

if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("baseline", type=Path)
    p.add_argument("optimized", type=Path)
    a = p.parse_args()
    print(json.dumps(stages(json.loads(a.baseline.read_text(encoding="utf-8")),
                            json.loads(a.optimized.read_text(encoding="utf-8"))), indent=2))
