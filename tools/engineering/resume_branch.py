"""Verify an uncertain single-file write against a pinned branch head."""
import re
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
    if not commit or commit.get("sha") != head or commit.get("parents") != [{"sha": intent.expected_head}]:
        return None
    if read_blob(head, path) != blob or read_head(branch) != head:
        return None
    return Evidence(intent, head, "commit:" + head + ":" + path + ":" + blob)
