"""Fail-closed provenance check for trusted report publisher."""
import re

def validate(report,pr,run,repository,*,trusted_workflow_id):
    if run.get("event")!="pull_request":
        raise ValueError("unexpected workflow event")
    for value in (report.get("run_id"),report.get("attempt"),run.get("id"),
                  run.get("run_attempt"),trusted_workflow_id,run.get("workflow_id")):
        if type(value) is not int or value<1:
            raise ValueError("invalid provenance identifier")
    if run["workflow_id"]!=trusted_workflow_id:
        raise ValueError("untrusted workflow")
    number=pr.get("number")
    if type(number) is not int or number<1:
        raise ValueError("invalid pull request number")
    if type(report.get("pr_number")) is not int or report["pr_number"]!=number:
        raise ValueError("report pull request mismatch")
    links=run.get("pull_requests")
    if not isinstance(links,list) or not any(
        isinstance(link,dict) and type(link.get("number")) is int
        and link["number"]==number
        and link.get("head",{}).get("sha")==pr.get("head",{}).get("sha")
        for link in links
    ):
        raise ValueError("run pull request mismatch")
    sha=report.get("commit")
    if not isinstance(sha,str) or not re.fullmatch(r"[0-9a-f]{40}",sha):
        raise ValueError("invalid commit")
    if pr.get("state")!="open" or pr.get("head",{}).get("sha")!=sha:
        raise ValueError("stale or closed pull request")
    if pr.get("base",{}).get("repo",{}).get("full_name")!=repository:
        raise ValueError("wrong repository")
    if run.get("head_sha")!=sha or run.get("id")!=report.get("run_id") or run.get("run_attempt")!=report.get("attempt"):
        raise ValueError("run provenance mismatch")
    if run.get("conclusion")!="success" or run.get("status")!="completed":
        raise ValueError("unsuccessful run")
    if run.get("repository",{}).get("full_name")!=repository:
        raise ValueError("wrong run repository")
    if type(pr.get("number")) is not int or pr["number"]<1:
        raise ValueError("invalid pull request number")
    return pr["number"]
