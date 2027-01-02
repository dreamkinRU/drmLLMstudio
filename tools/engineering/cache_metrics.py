#!/usr/bin/env python3
"""Aggregate CACHE_METRIC lines from Fast/Production job logs into a hit-rate report.

Usage: python tools/engineering/cache_metrics.py <run-id> [<run-id>...]
Reads failed+successful job logs via `gh`, extracts CACHE_METRIC rows written by
the "Report cache metrics" step (ci-turbo/#105 format), prints per-component
hit rate and wall time. Read-only; no cache or workflow is modified.
"""
import json
import re
import subprocess
import sys
from collections import Counter

METRIC_RE = re.compile(r"CACHE_METRIC\s+(\S+)\s+(.*)")


def job_logs(run_id: int) -> str:
    jobs = subprocess.run(
        ["gh", "run", "view", str(run_id), "--json", "jobs"],
        capture_output=True, text=True, check=True,
    )
    names = [j["databaseId"] for j in json.loads(jobs.stdout)["jobs"]]
    out = []
    for jid in names:
        log = subprocess.run(
            ["gh", "api", f"repos/dreamkinRU/drmLLMstudio/jobs/{jid}/logs"],
            capture_output=True, text=True,
        )
        if log.returncode == 0:
            out.append(log.stdout)
    return "\n".join(out)


def parse(text: str) -> dict[str, Counter]:
    stats: dict[str, Counter] = {}
    for line in text.splitlines():
        m = METRIC_RE.search(line)
        if not m:
            continue
        comp, rest = m.group(1), m.group(2)
        if "=" in comp:  # tolerate "name=value" without space
            comp = comp.split("=", 1)[0]
        hit = re.search(r"hit=(\S+)", rest)
        stats.setdefault(comp, Counter())["hit" if hit and hit.group(1) == "true" else "miss"] += 1
    return stats


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    total: dict[str, Counter] = {}
    for run_id in sys.argv[1:]:
        stats = parse(job_logs(int(run_id)))
        for comp, c in stats.items():
            total.setdefault(comp, Counter()).update(c)
    if not total:
        print("NO CACHE_METRIC found (runs predate the metrics step or logs expired)")
        return 1
    for comp, c in sorted(total.items()):
        n = sum(c.values())
        print(f"{comp}: hit={c['hit']}/{n} ({100*c['hit']/n:.0f}%) miss={c['miss']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
