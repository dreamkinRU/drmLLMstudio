"""Verify a narrowly scoped expected GitHub commit; fail closed."""
from resume_evidence import Evidence
from agent_resume import SHA

def verify_commit(intent, read_commit):
    # Only explicit immutable commit targets are supported.
    prefix = "commit:"
    if not intent.target.startswith(prefix):
        return None
    expected = intent.target[len(prefix):]
    if not SHA.fullmatch(expected):
        return None
    if intent.verification != "exact-commit-parent":
        return None
    result = read_commit(expected)
    if result is None or result.get("sha") != expected:
        return None
    parents = result.get("parents")
    if not isinstance(parents, list) or len(parents) != 1:
        return None
    if parents[0].get("sha") != intent.expected_head:
        return None
    return Evidence(intent, expected, "commit:" + expected)
