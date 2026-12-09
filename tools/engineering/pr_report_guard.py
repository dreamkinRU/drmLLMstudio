"""Fail-closed provenance check for trusted report publisher."""
import re

def validate(report,pr,run,repository):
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
