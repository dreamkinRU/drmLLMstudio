"""Verify an uncertain single-file write against a pinned branch head."""
from agent_resume import SHA
from resume_evidence import Evidence

def verify_file(intent, read_head, read_commit, read_blob):
    # target: file:<branch>:<path>:<expected blob SHA>
    parts = intent.target.split(":", 3)
    if len(parts) != 4 or parts[0] != "file" or intent.verification != "branch-file-blob":
        return None
    _, branch, path, blob = parts
    if not branch or not path or not SHA.fullmatch(blob):
        return None
    head = read_head(branch)
    if not isinstance(head, str) or not SHA.fullmatch(head):
        return None
    commit = read_commit(head)
    if not isinstance(commit, dict) or commit.get("sha") != head:
        return None
    parents = commit.get("parents")
    if not isinstance(parents, list) or len(parents) != 1 or not isinstance(parents[0], dict) or parents[0].get("sha") != intent.expected_head:
        return None
    # Caller must supply the complete, untruncated changed-file list.
    files = commit.get("files")
    if commit.get("files_complete") is not True or not isinstance(files, list) or len(files) != 1:
        return None
    if not isinstance(files[0], dict) or files[0].get("filename") != path or files[0].get("status") not in ("added", "modified"):
        return None
    if read_blob(head, path) != blob or read_head(branch) != head:
        return None
    return Evidence(intent, head, "commit:" + head + ":" + path + ":" + blob)
