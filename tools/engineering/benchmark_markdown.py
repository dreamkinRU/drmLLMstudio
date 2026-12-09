import argparse
import json
from pathlib import Path
from benchmark_summary import summarize

def render(data):
    s=summarize(data)
    return ("## Cold / warm benchmark\n\n"
            "| Baseline | Optimized | Saved | Speedup |\n|---:|---:|---:|---:|\n"
            f"| {s['baseline_seconds']:.1f}s | {s['optimized_seconds']:.1f}s | {s['saved_seconds']:.1f}s | {s['speedup']:.2f}x |\n\n"
            "Sequential experiment; includes dependency and OS cache warming. Required CI is independent.\n")

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("report",type=Path)
    a=p.parse_args()
    print(render(json.loads(a.report.read_text(encoding="utf-8"))))
