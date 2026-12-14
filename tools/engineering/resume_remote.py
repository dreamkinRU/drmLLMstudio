"""Read-only GitHub evidence adapter."""
from urllib.parse import quote, urlencode
from resume_github import GitHubBackend
from resume_branch import verify_file
from resume_verify import verify_commit

class RemoteEvidence:
    def __init__(self, backend: GitHubBackend, repository):
        self.backend = backend
        self.root = "https://api.github.com/repos/" + repository
        if not backend.url.startswith(self.root + "/contents/"):
            raise ValueError("repository mismatch")

    def get(self, suffix):
        return self.backend._request("GET", self.root + suffix)

    def head(self, branch):
        return self.get("/git/ref/heads/" + quote(branch, safe="/"))["object"]["sha"]

    def commit(self, sha):
        # A page of two entries suffices to reject any multi-file commit.
        data = self.get("/commits/" + quote(sha, safe="") + "?per_page=2&page=1")
        files = data.get("files")
        return {**data, "files_complete": isinstance(files, list) and len(files) < 2}

    def blob(self, sha, path):
        data = self.get("/contents/" + quote(path, safe="/") + "?" + urlencode({"ref": sha}))
        return data.get("sha") if data.get("type") == "file" else None

    def verify(self, intent):
        if intent.verification == "branch-file-blob":
            return verify_file(intent, self.head, self.commit, self.blob)
        if intent.verification == "exact-commit-parent":
            return verify_commit(intent, self.commit)
        return None
