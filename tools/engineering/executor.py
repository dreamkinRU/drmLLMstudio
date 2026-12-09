"""Trusted local CLI, not a network service. Run only trusted repository code."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys

TASKS = {
    "core-tests": ("cargo", "test", "--workspace", "--locked"),
    "web-gateway-tests": ("node", "--test", "apps/web-lite/gateway/gateway.test.mjs"),
}

def validate(task):
    if not isinstance(task, dict) or set(task) != {"schema", "task", "runs", "timeout_seconds"}:
        raise ValueError("invalid task fields")
    if type(task["schema"]) is not int or task["schema"] != 1:
        raise ValueError("unsupported schema")
    if not isinstance(task["task"], str) or task["task"] not in TASKS:
        raise ValueError("unknown task")
    for key, maximum in (("runs", 20), ("timeout_seconds", 3600)):
        if type(task[key]) is not int or not 1 <= task[key] <= maximum:
            raise ValueError(f"invalid {key}")
    return task

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        with args.task.open("rb") as stream:
            raw = stream.read(8193)
        if len(raw) > 8192:
            raise ValueError("task too large")
        task = validate(json.loads(raw))
        command = TASKS[task["task"]]
        executable = shutil.which(command[0])
        if executable is None:
            raise ValueError("required executable not found")
    except (ValueError, OSError) as exc:
        print(json.dumps({"schema": 1, "status": "rejected", "reason": str(exc)}))
        return 2
    result = subprocess.run([sys.executable, str(Path(__file__).with_name("measure.py")),
        "--output", str(args.output.resolve()), "--phase", "warm",
        "--runs", str(task["runs"]), "--timeout", str(task["timeout_seconds"]),
        "--", executable, *command[1:]], capture_output=True, text=True)
    try:
        summary = json.loads(result.stdout)
    except ValueError:
        summary = None
    valid = result.returncode == 0 and isinstance(summary, dict) and summary.get("valid") is True
    print(json.dumps({"schema": 1, "task": task["task"],
                      "status": "passed" if valid else "failed",
                      "measurement": summary}))
    return 0 if valid else 1

if __name__ == "__main__":
    raise SystemExit(main())
