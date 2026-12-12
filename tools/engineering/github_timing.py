"""Read-only GitHub Actions telemetry import using the REST API."""
import argparse
import json
import os
import re
from urllib.request import Request, urlopen
from testing_report import normalize
from github_http_diagnostics import fail_closed_fetch
from api_collection_metrics import measure

def fetch(path, token):
    request = Request("https://api.github.com" + path, headers={
        "Authorization": "Bearer " + token,
        "Accept": "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28"})
    category = "jobs" if "/jobs?" in path else "listing" if "/actions/runs?" in path else "attempt"
    with measure(category) as received:
        with fail_closed_fetch(request, urlopen, 30) as response:
            data = response.read()
            received(len(data))
            return json.loads(data)

def collect(repo, run_id, attempt, token, environment, mode, workload, reader=fetch):
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo) or min(run_id, attempt)<1:
        raise ValueError("invalid repository or run identifier")
    root = f"/repos/{repo}/actions/runs/{run_id}/attempts/{attempt}"
    run = reader(root, token)
    if run.get("status") != "completed":
        raise ValueError("run attempt is not complete")
    jobs = []
    page = 1
    while True:
        batch = reader(f"{root}/jobs?per_page=100&page={page}", token)
        items = batch["jobs"]
        jobs.extend(items)
        if len(jobs) >= batch["total_count"]:
            break
        if not items:
            raise ValueError("incomplete job pagination")
        page += 1
    if len({j["id"] for j in jobs}) != len(jobs):
        raise ValueError("duplicate jobs")
    return normalize(run, jobs, environment, mode, workload)

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("repo")
    p.add_argument("run_id", type=int)
    p.add_argument("attempt", type=int)
    p.add_argument("--environment", required=True)
    p.add_argument("--workload", required=True)
    p.add_argument("--mode", choices=["baseline","optimized"], required=True)
    a = p.parse_args()
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token:
        p.error("GH_TOKEN or GITHUB_TOKEN required")
    print(json.dumps(collect(a.repo,a.run_id,a.attempt,token,a.environment,a.mode,a.workload), indent=2))

if __name__ == "__main__":
    main()
