"""GitHub Contents API adapter for an existing checkpoint file."""
import base64
import json
import re
from urllib.parse import quote, urlencode
from urllib.request import Request, urlopen

class GitHubBackend:
    def __init__(self, repository, branch, path, token, timeout=15):
        if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repository):
            raise ValueError("invalid repository")
        if not branch or branch in ("main", "master", "refs/heads/main", "refs/heads/master"):
            raise ValueError("use a dedicated checkpoint branch")
        if not path or any(p in ("", ".", "..") for p in path.split("/")):
            raise ValueError("invalid path")
        if not token or timeout <= 0:
            raise ValueError("token and positive timeout required")
        self.url = "https://api.github.com/repos/" + repository + "/contents/" + quote(path, safe="/")
        self.branch = branch
        self.timeout = timeout
        self.headers = {"Authorization": "Bearer " + token,
                        "Accept": "application/vnd.github+json",
                        "X-GitHub-Api-Version": "2022-11-28"}

    def _request(self, method, url, payload=None):
        data = None if payload is None else json.dumps(payload).encode("utf-8")
        request = Request(url, data=data, method=method,
                          headers={**self.headers, "Content-Type": "application/json"})
        with urlopen(request, timeout=self.timeout) as response:
            return json.load(response)

    def read(self):
        result = self._request("GET", self.url + "?" + urlencode({"ref": self.branch}))
        if result.get("type") != "file" or result.get("encoding") != "base64":
            raise ValueError("unexpected checkpoint response")
        token = result["sha"]
        if not re.fullmatch(r"[0-9a-f]{40}", token):
            raise ValueError("invalid blob token")
        raw = base64.b64decode("".join(result["content"].split()), validate=True).decode("utf-8")
        return raw, token

    def cas(self, token, raw):
        if not re.fullmatch(r"[0-9a-f]{40}", token):
            raise ValueError("invalid blob token")
        # No retry: a transport failure can mean the commit succeeded.
        return self._request("PUT", self.url, {
            "message": "Update agent checkpoint",
            "content": base64.b64encode(raw.encode("utf-8") if isinstance(raw, str) else raw).decode("ascii"),
            "sha": token,
            "branch": self.branch,
        })
