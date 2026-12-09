"""Aggregate repeated cold/warm observations for one commit."""
import argparse
import json
import math
import statistics
from pathlib import Path

def aggregate(rows):
    if not rows:
        raise ValueError("no observations")
    commit=rows[0]["commit"]
    seen=set()
    for r in rows:
        if r["schema"]!=1 or r["kind"]!="sequential-cold-warm" or r["commit"]!=commit:
            raise ValueError("incompatible observation")
        k=(r["run_id"],r["attempt"])
        if k in seen:
            raise ValueError("duplicate observation")
        seen.add(k)
        if not all(math.isfinite(r[k]) and r[k]>0 for k in ("baseline_seconds","optimized_seconds")):
            raise ValueError("invalid duration")
    def stats(values):
        values=sorted(values)
        return {"p50":statistics.median(values),"p95":values[math.ceil(.95*len(values))-1]}
    return {"schema":1,"commit":commit,"samples":len(rows),
            "baseline_seconds":stats([r["baseline_seconds"] for r in rows]),
            "optimized_seconds":stats([r["optimized_seconds"] for r in rows]),
            "paired_speedup":stats([r["baseline_seconds"]/r["optimized_seconds"] for r in rows]),
            "warning":"Exploratory: runner equivalence not verified; small samples do not establish stable percentiles."}

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("files",nargs="+",type=Path)
    a=p.parse_args()
    print(json.dumps(aggregate([json.loads(f.read_text(encoding="utf-8")) for f in a.files]),indent=2))
