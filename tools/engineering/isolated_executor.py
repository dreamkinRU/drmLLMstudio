"""Run trusted committed tasks in a disposable checkout, not a sandbox."""
import argparse
import json
import tempfile
from pathlib import Path
import subprocess
import sys
from worktrees import isolated_checkout
from snapshot_manifest import capture

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--revision", default="HEAD")
    args = parser.parse_args()
    task, output = args.task.resolve(), args.output.resolve()
    repo = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip()).resolve()
    if output.is_relative_to(repo):
        parser.error("output must be outside source checkout")
    executor = Path(__file__).with_name("executor.py").resolve()
    with isolated_checkout(repo, args.revision) as (checkout, _commit):
        provenance = capture(checkout)
        if provenance["manifest"]["commit"] != _commit:
            raise ValueError("checkout commit mismatch")
        output.mkdir(parents=True, exist_ok=True)
        run_output = Path(tempfile.mkdtemp(prefix="isolated-", dir=output))
        (run_output / "snapshot.json").write_text(json.dumps(provenance, indent=2), encoding="utf-8")
        return subprocess.run([sys.executable, str(executor), str(task),
                               "--output", str(run_output)], cwd=checkout).returncode

if __name__ == "__main__":
    raise SystemExit(main())
