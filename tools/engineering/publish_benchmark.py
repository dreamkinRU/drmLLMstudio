"""Publish trusted GitHub benchmark metadata; never execute candidate content."""
import json
import os
import re
from urllib.request import Request, urlopen
from report_publication import publication
from github_timing import collect
from benchmark_summary import summarize

def api(path, token, method="GET", body=None):
    req=Request("https://api.github.com"+path, method=method,
        data=None if body is None else json.dumps(body).encode(),
        headers={"Authorization":"Bearer "+token,"Accept":"application/vnd.github+json",
                 "Content-Type":"application/json","X-GitHub-Api-Version":"2022-11-28"})
    with urlopen(req,timeout=30) as response:
        return json.load(response)

def publish(repo, run_id, attempt, token, reader=api):
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+",repo) or min(run_id,attempt)<1:
        raise ValueError("invalid input")
    root="/repos/"+repo
    workflow=reader(root+"/actions/workflows/engineering-ab-cache.yml",token)
    run=reader(f"{root}/actions/runs/{run_id}/attempts/{attempt}",token)
    if run.get("event")!="pull_request" or run.get("workflow_id")!=workflow["id"]:
        raise ValueError("unexpected workflow or event")
    links=run.get("pull_requests",[])
    if len(links)!=1:
        raise ValueError("expected exactly one associated PR")
    number=links[0]["number"]
    if type(number) is not int or number<1:
        raise ValueError("invalid PR")
    pr=reader(f"{root}/pulls/{number}",token)
    report=summarize(collect(repo,run_id,attempt,token,"windows-2025-vs2026","optimized","rust-workspace",reader))
    report["pr_number"]=number
    comments=[]
    for page in range(1,101):
        batch=reader(f"{root}/issues/{number}/comments?per_page=100&page={page}",token)
        comments.extend(batch)
        if len(batch)<100:
            break
    else:
        raise ValueError("comment pagination limit exceeded")
    action=publication(report,pr,run,repo,workflow["id"],comments,"github-actions[bot]")
    if reader(f"{root}/pulls/{number}",token)["head"]["sha"]!=report["commit"]:
        raise ValueError("PR changed before publication")
    if action["action"]=="create":
        reader(f"{root}/issues/{number}/comments",token,"POST",{"body":action["body"]})
    elif action["action"]=="update":
        reader(f"{root}/issues/comments/{action['id']}",token,"PATCH",{"body":action["body"]})
    return action["action"]

if __name__=="__main__":
    print(publish(os.environ["GITHUB_REPOSITORY"],int(os.environ["RUN_ID"]),
                  int(os.environ["ATTEMPT"]),os.environ["GH_TOKEN"]))
