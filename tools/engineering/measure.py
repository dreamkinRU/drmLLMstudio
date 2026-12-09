"""Local wall-clock baseline runner; Python 3.10+, standard library only."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import time
import uuid

def percentile(values, p):
    return sorted(values)[max(0, math.ceil(len(values) * p) - 1)]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--phase", choices=["cold", "warm"], required=True)
    parser.add_argument("--timeout", type=float, default=900)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command
    if command[:1] == ["--"]:
        command = command[1:]
    if not command or args.runs < 1 or args.timeout <= 0 or not math.isfinite(args.timeout):
        parser.error("command, positive runs and finite positive timeout required")
    if args.phase == "cold" and args.runs != 1:
        parser.error("cold runs require external reset and --runs 1")
    root = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())
    def git(*argv):
        return subprocess.check_output(["git", *argv], cwd=root)
    commit = git("rev-parse", "HEAD").decode().strip()
    if git("status", "--porcelain", "--untracked-files=normal"):
        parser.error("use a clean worktree for comparable measurements")
    output = args.output.resolve()
    if output.is_relative_to(root):
        parser.error("store measurement output outside the worktree")
    output.mkdir(parents=True, exist_ok=True)
    run_dir = output / uuid.uuid4().hex
    run_dir.mkdir()
    rows = []
    for index in range(args.runs):
        log = run_dir / f"{index}.log"
        with log.open("wb") as stream:
            start = time.monotonic_ns()
            try:
                result = subprocess.run(command, cwd=root, stdout=stream,
                                        stderr=subprocess.STDOUT, timeout=args.timeout,
                                        shell=False)
                status = "passed" if result.returncode == 0 else "failed"
                code = result.returncode
            except subprocess.TimeoutExpired:
                status, code = "timeout", None
            except OSError:
                status, code = "launch_error", None
            elapsed = (time.monotonic_ns() - start) / 1e6
        rows.append({"status": status, "exit_code": code, "wall_ms": elapsed,
                     "log_bytes": log.stat().st_size, "log": log.name})
        if status != "passed":
            break
    valid = len(rows) == args.runs and all(row["status"] == "passed" for row in rows)
    times = [row["wall_ms"] for row in rows]
    report = {"schema": 1, "commit": commit, "phase": args.phase,
              "command_sha256": hashlib.sha256(json.dumps(command).encode()).hexdigest(),
              "platform": os.name, "requested_runs": args.runs, "valid": valid,
              "runs": rows, "p50_ms": statistics.median(times) if valid else None,
              "p95_ms": percentile(times, .95) if valid else None}
    temporary = run_dir / "report.tmp"
    temporary.write_text(json.dumps(report, indent=2), encoding="utf-8")
    temporary.replace(run_dir / "report.json")
    print(json.dumps({"report": str(run_dir / "report.json"), "valid": valid,
                      "p50_ms": report["p50_ms"], "p95_ms": report["p95_ms"]}))
    return 0 if valid else 1

if __name__ == "__main__":
    raise SystemExit(main())
