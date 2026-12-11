"""Read-only Actions collection. Raw logs remain in memory."""
import argparse
import io
import json
import os
import re
from urllib.request import Request, urlopen
from urllib.error import HTTPError
from zipfile import ZipFile, BadZipFile
from github_timing import fetch
from ci_evidence import report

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
    if run.get("status")=="completed":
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
    with urlopen(req,timeout=60) as response:
        data=response.read(64_000_001)
    if len(data)>64_000_000:
        raise ValueError("archive limit")
    return data

def main():
    p=argparse.ArgumentParser()
    p.add_argument("repo")
    p.add_argument("cycle")
    p.add_argument("runs",nargs="+",help="run_id:attempt")
    a=p.parse_args()
    token=os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token:
        p.error("token required")
    with open(a.cycle,encoding="utf-8") as f:
        cycle=json.load(f)
    records=[collect(a.repo,*map(int,r.split(":")),token) for r in a.runs]
    print(json.dumps(report(records,cycle),indent=2))

if __name__=="__main__":
    main()
