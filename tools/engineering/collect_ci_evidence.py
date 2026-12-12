"""Read-only Actions collection. Raw logs remain in memory."""
import argparse
import io
import json
import os
import re
from urllib.parse import urlencode
from urllib.request import Request, urlopen
from urllib.error import HTTPError
from zipfile import ZipFile, BadZipFile
from github_timing import fetch
from api_collection_metrics import measure
from ci_evidence import report, REQUIRED_GATES
from testing_report import stamp

def collect(repo, run_id, attempt, token, reader=fetch, archive=None):
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo) or min(run_id, attempt)<1:
        raise ValueError("invalid run identity")
    root=f"/repos/{repo}/actions/runs/{run_id}/attempts/{attempt}"
    run=reader(root,token)
    if run["id"] != run_id or run["run_attempt"] != attempt:
        raise ValueError("attempt mismatch")
    jobs=[]
    page=1
    while True:
        batch=reader(f"{root}/jobs?per_page=100&page={page}",token)
        jobs.extend(batch["jobs"])
        if len(jobs)==batch["total_count"]:
            break
        if not batch["jobs"] or len(jobs)>batch["total_count"]:
            raise ValueError("incomplete pagination")
        page+=1
    logs={}
    if run.get("status")=="completed" and any(j.get("conclusion")=="failure" for j in jobs):
        try:
            with ZipFile(io.BytesIO((archive or download)(root+"/logs",token))) as z:
                for job in jobs:
                    if job.get("conclusion")!="failure":
                        continue
                    steps={}
                    for step in job.get("steps",[]):
                        if step.get("conclusion")!="failure":
                            continue
                        prefix=job["name"]+"/"+str(step["number"])+"_"
                        matches=[n for n in z.namelist() if n.startswith(prefix) and n.endswith(".txt")]
                        if len(matches)==1 and z.getinfo(matches[0]).file_size<=8_000_000:
                            steps[str(step["number"])]=z.read(matches[0]).decode("utf-8",errors="replace")
                    logs[str(job["id"])]=steps
        except (HTTPError, OSError, ValueError, BadZipFile):
            pass
    return {"run":run,"jobs":jobs,"logs":logs}

def download(path,token):
    req=Request("https://api.github.com"+path,headers={"Authorization":"Bearer "+token,"Accept":"application/vnd.github+json"})
    with measure("archive") as received:
        with urlopen(req,timeout=60) as response:
            data=response.read(64_000_001)
            received(len(data))
        if len(data)>64_000_000:
            raise ValueError("archive limit")
        return data

def discover_runs(repo, sha, event, token, reader=fetch):
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo) or not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError("invalid repository or SHA")
    runs = {}
    page = 1
    while True:
        query = urlencode({"head_sha":sha,"event":event,"per_page":100,"page":page})
        batch = reader(f"/repos/{repo}/actions/runs?{query}", token)
        for run in batch["workflow_runs"]:
            if run["head_sha"] != sha or run["event"] != event or run["id"] in runs:
                raise ValueError("inconsistent run discovery")
            runs[run["id"]] = run
        if len(runs) == batch["total_count"]:
            break
        if not batch["workflow_runs"] or len(runs) > batch["total_count"]:
            raise ValueError("incomplete run discovery")
        page += 1
    return list(runs.values())


def discover(repo, sha, event, token, reader=fetch):
    return [(r["id"], a) for r in discover_runs(repo, sha, event, token, reader)
            for a in range(1, r["run_attempt"]+1)]

def main():
    p=argparse.ArgumentParser()
    p.add_argument("repo")
    p.add_argument("cycle")
    p.add_argument("--discover",action="store_true")
    p.add_argument("--require-complete",action="store_true")
    p.add_argument("--event",default="pull_request")
    p.add_argument("runs",nargs="*",help="run_id:attempt")
    a=p.parse_args()
    token=os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token:
        p.error("token required")
    with open(a.cycle,encoding="utf-8") as f:
        cycle=json.load(f)
    identities = discover(a.repo,cycle["sha"],a.event,token) if a.discover else [tuple(map(int,r.split(":"))) for r in a.runs]
    records=[collect(a.repo,*identity,token) for identity in identities]
    if a.discover and not cycle.get("started_at"):
        starts = [r["run"].get("created_at") for r in records if r["run"].get("run_attempt")==1]
        if starts and all(stamp(s) for s in starts):
            cycle["started_at"] = min(stamp(s) for s in starts).isoformat()
    result = report(records,cycle)
    print(json.dumps(result,indent=2))
    if a.require_complete:
        if not a.discover or set(cycle.get("required_workflows", [])) != set(REQUIRED_GATES):
            p.error("strict verification requires discovery and the full gate profile")
        if result["gates"]["status"] != "PASS" or result["cycle"]["status"] != "PASS":
            raise SystemExit(1)

if __name__=="__main__":
    main()
