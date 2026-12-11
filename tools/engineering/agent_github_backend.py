"""GitHub Git Data transport for a pre-provisioned, protected ledger branch.

Require no force pushes, deletion or external writers. The ledger ref is the
authoritative publication pointer; updating another ref is not atomic with it.
"""
import base64
import json
import re
from urllib.request import Request, urlopen
from urllib.error import HTTPError


class GitHubBackend:
    def __init__(self, repository, branch, token, request=None):
        if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repository):
            raise ValueError("invalid repository")
        if not re.fullmatch(r"engineering/ledger/[A-Za-z0-9_-]+", branch):
            raise ValueError("dedicated ledger branch required")
        self.base = "https://api.github.com/repos/" + repository
        self.ref = "heads/" + branch
        self.token = token
        self.request = request or self._request

    def _request(self, method, path, body=None):
        req = Request(self.base + path, method=method,
                      data=None if body is None else json.dumps(body).encode(),
                      headers={"Authorization": "Bearer " + self.token,
                               "Accept": "application/vnd.github+json",
                               "Content-Type": "application/json",
                               "X-GitHub-Api-Version": "2022-11-28"})
        with urlopen(req, timeout=30) as response:
            return json.load(response)

    def _head(self):
        return self.request("GET", "/git/ref/" + self.ref)["object"]["sha"]

    def read(self):
        revision = self._head()
        commit = self.request("GET", "/git/commits/" + revision)
        tree = self.request("GET", "/git/trees/" + commit["tree"]["sha"])
        entries = [e for e in tree["tree"] if e["path"] == "ledger.json"
                   and e["type"] == "blob" and e["mode"] == "100644"]
        if tree.get("truncated") or len(entries) != 1:
            raise ValueError("invalid ledger tree")
        blob = self.request("GET", "/git/blobs/" + entries[0]["sha"])
        if blob["encoding"] != "base64":
            raise ValueError("invalid blob encoding")
        return revision, base64.b64decode(blob["content"]).decode("utf-8")

    def compare_and_swap(self, revision, raw):
        if self._head() != revision:
            return False
        parent = self.request("GET", "/git/commits/" + revision)
        tree = self.request("POST", "/git/trees", {
            "base_tree": parent["tree"]["sha"],
            "tree": [{"path": "ledger.json", "mode": "100644",
                      "type": "blob", "content": raw}]})
        child = self.request("POST", "/git/commits", {
            "message": "Advance coordination ledger", "tree": tree["sha"],
            "parents": [revision]})["sha"]
        try:
            self.request("PATCH", "/git/refs/" + self.ref,
                         {"sha": child, "force": False})
        except HTTPError as exc:
            if exc.code in (409, 422) and self._head() != revision:
                return False
            raise
        return True
