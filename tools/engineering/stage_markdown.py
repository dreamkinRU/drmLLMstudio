import argparse
import json
from pathlib import Path
from stage_comparison import stages

def label(value):
    # Escape markup and prevent injected mentions or HTML in report labels.
    return "".join(c if c.isalnum() or c in " ._-/" else " " for c in value)[:160]

def number(value, suffix):
    return f"{value:.2f}{suffix}" if isinstance(value,(int,float)) else "—"

def render(data):
    lines=["## Stage comparison (exploratory)", "",
           "| Stage | Baseline | Optimized | Speedup |",
           "|---|---:|---:|---:|"]
    def add(name,row):
        lines.append("| "+label(name)+" | "+" | ".join(
            number(row[k],suffix) for k,suffix in
            (("baseline_seconds","s"),("optimized_seconds","s"),("speedup","x")))+" |")
    for job in data["jobs"]:
        add(job["name"],job)
        for step in job["steps"]:
            add("  "+job["name"]+" / "+step["name"],step)
    lines.extend(["","Matching labels do not prove equivalent workloads. Missing ratios are not zero. Parallel durations are not additive."])
    return "\n".join(lines)+"\n"

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("baseline",type=Path)
    p.add_argument("optimized",type=Path)
    a=p.parse_args()
    print(render(stages(json.loads(a.baseline.read_text(encoding="utf-8")),
                        json.loads(a.optimized.read_text(encoding="utf-8")))))
