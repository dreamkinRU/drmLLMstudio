"""Build an idempotent PR comment from verified run metadata."""
from pr_report_guard import validate

def publication(report, pr, run, repository, workflow_id, comments, bot_login):
    number=validate(report,pr,run,repository,trusted_workflow_id=workflow_id)
    marker=f"<!-- drm-benchmark:{number}:{report['commit']} -->"
    body=marker+"\nEngineering benchmark completed.\n\n"+f"Run: https://github.com/{repository}/actions/runs/{run['id']}\nAttempt: {run['run_attempt']}"
    matches=[c for c in comments if c.get("user",{}).get("login")==bot_login and isinstance(c.get("body"),str) and c["body"].splitlines()[:1]==[marker]]
    if len(matches)>1:
        raise ValueError("ambiguous report comments")
    if matches:
        cid=matches[0].get("id")
        if type(cid) is not int or cid<1:
            raise ValueError("invalid comment id")
        if matches[0]["body"]==body:
            return {"action":"noop","id":cid,"body":body}
        return {"action":"update","id":cid,"body":body}
    return {"action":"create","pr":number,"body":body}
