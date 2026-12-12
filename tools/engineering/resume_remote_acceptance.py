"""Opt-in live acceptance; writes only to a unique probe branch."""
import json
import os
import subprocess
import sys
from unittest.mock import patch
from agent_resume import Checkpoint
from resume_journal import Journal
from resume_github import GitHubBackend
from resume_claim import finish

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def main():
    repo = os.environ["GITHUB_REPOSITORY"]
    head = os.environ["RESUME_SOURCE_SHA"]
    require(repo == "dreamkinRU/drmLLMstudio", "wrong repository")
    event = os.environ["GITHUB_EVENT_NAME"]
    if event == "pull_request":
        with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as stream:
            pr = json.load(stream)["pull_request"]
        require(pr["number"] == 151 and pr["head"]["repo"]["full_name"] == repo
                and pr["head"]["ref"] == "engineering/resume-v1-150"
                and pr["base"]["ref"] == "main" and pr["head"]["sha"] == head,
                "wrong PR source")
    else:
        require(event == "workflow_dispatch" and os.environ["GITHUB_REF"] ==
                "refs/heads/engineering/resume-v1-150" and head == os.environ["GITHUB_SHA"],
                "wrong source")
    require(subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip() == head,
            "checkout mismatch")
    branch = "engineering/resume-probe-151-" + str(int(os.environ["GITHUB_RUN_ID"])) + "-" + str(int(os.environ["GITHUB_RUN_ATTEMPT"]))
    token = os.environ["GITHUB_TOKEN"]
    journal = GitHubBackend(repo, branch, "agent-checkpoint.json", token)
    queue = GitHubBackend(repo, branch, "agent-queue.json", token)
    root = "https://api.github.com/repos/" + repo
    import base64
    journal._request("POST", root + "/git/refs", {"ref":"refs/heads/"+branch,"sha":head})
    for backend, raw in [(journal, Journal(Checkpoint(151,head)).encode()),
                         (queue,json.dumps({"version":1,"tasks":[{"id":151,"resources":["core"],"dependencies":[]}],"claims":{}}))]:
        backend._request("PUT",backend.url,{"message":"Initialize isolated probe","branch":branch,"content":base64.b64encode(raw.encode()).decode()})
    def cli():
        p = subprocess.run([sys.executable,os.path.join(os.path.dirname(__file__),"resume_cli.py"),
            "--repository",repo,"--branch",branch,"--queue-path","agent-queue.json","--owner","probe"],capture_output=True,text=True,check=True)
        return json.loads(p.stdout)
    require(cli()["status"] == "RESERVED","initial reservation failed")
    raw, blob = queue.read()
    require(json.loads(raw)["claims"] == {"151":"probe"},"reservation missing")
    # Simulate loss only after the actual remote write returns successfully.
    original = queue.cas
    def lost(token, raw):
        original(token,raw)
        raise TimeoutError("simulated lost response")
    with patch.object(queue,"cas",side_effect=lost):
        try:
            finish(queue,"probe",151,head,{151})
        except TimeoutError:
            pass
        else:
            raise RuntimeError("fault not injected")
    fresh = GitHubBackend(repo,branch,"agent-queue.json",token)
    raw, blob = fresh.read()
    require(json.loads(raw)["completed"]["151"]["head_sha"] == head,"completion missing")
    require(finish(fresh,"probe",151,head,{151}) is False,"replay wrote again")
    require(fresh.read()[1] == blob,"replay changed blob")
    require(cli()["status"] == "IDLE","completed task redispatched")
    print(json.dumps({"branch":branch,"head":head,"result":"PASS","fault":"simulated after real write"}))

if __name__ == "__main__":
    main()
