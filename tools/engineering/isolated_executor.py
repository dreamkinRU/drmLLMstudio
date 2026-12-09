"""Run trusted committed tasks in a disposable checkout, not a sandbox."""
import argparse
from pathlib import Path
import subprocess
import sys
from worktrees import isolated_checkout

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
        return subprocess.run([sys.executable, str(executor), str(task),
                               "--output", str(output)], cwd=checkout).returncode

if __name__ == "__main__":
    raise SystemExit(main())
