"""Reserve and finish tasks using one compare-and-swap queue snapshot.

Legacy version 1 has tasks and claims.  Version 2 additionally records
completed tasks with their immutable verified head and owner.  A completion
publishes both the verified SHA and the removal of its claim in one CAS write.
"""
import json
from agent_resume import SHA
from resume_queue import decode_queue
from resume_select import select


def _read(backend):
    raw, token = backend.read()

    def unique(pairs):
        out = {}
        for k, v in pairs:
            if k in out:
                raise ValueError("duplicate key")
            out[k] = v
        return out

    data = json.loads(raw, object_pairs_hook=unique)
    if not isinstance(data, dict):
        raise ValueError("invalid reservation snapshot")
    revision = data.get("revision", 0)
    if type(revision) is not int or revision < 0:
        raise ValueError("invalid reservation revision")
    fields = set(data) - {"revision"}
    version = data.get("version")
    if (type(version) is not int or
        (version == 1 and fields != {"version", "tasks", "claims"}) or
        (version == 2 and fields != {"version", "tasks", "claims", "completed"}) or
        version not in (1, 2) or type(data["claims"]) is not dict):
        raise ValueError("invalid reservation snapshot")
    tasks = decode_queue(json.dumps({"version": 1, "tasks": data["tasks"]}))
    by_id = {str(t.id): t for t in tasks}
    claims = data["claims"]
    if any(k not in by_id or not isinstance(v, str) or not v.strip()
           for k, v in claims.items()):
        raise ValueError("invalid claim")
    if len(set(claims.values())) != len(claims):
        raise ValueError("ambiguous owner")
    completed = data.get("completed", {})
    if type(completed) is not dict:
        raise ValueError("invalid completed tasks")
    if any(k not in by_id or k in claims or type(v) is not dict or
           set(v) != {"head_sha", "owner"} or
           type(v["head_sha"]) is not str or not SHA.fullmatch(v["head_sha"]) or
           type(v["owner"]) is not str or not v["owner"].strip()
           for k, v in completed.items()):
        raise ValueError("invalid completed task")
    return data, token, tasks, by_id


def _encode(data):
    data["revision"] = data.get("revision", 0) + 1
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode()


def claim(backend, owner, verified, allowed=None, expected_revision=None):
    if not isinstance(owner, str) or not owner.strip():
        raise ValueError("owner required")
    data, token, tasks, by_id = _read(backend)
    claims = data["claims"]
    existing = [by_id[k] for k, v in claims.items() if v == owner]
    if len(existing) > 1:
        raise ValueError("ambiguous owner")
    if existing:
        return existing[0]
    if expected_revision is not None and data.get("revision", 0) != expected_revision:
        return None
    completed_ids = {int(k) for k in data.get("completed", {})}
    # An active reservation is authoritative until atomically finished.
    verified = (set(verified) - {int(k) for k in claims}) | completed_ids
    chosen = select([t for t in tasks if allowed is None or t.id in allowed],
                    [by_id[k] for k in claims], verified)
    if chosen is None:
        return None
    claims[str(chosen.id)] = owner
    backend.cas(token, _encode(data))
    return chosen


def release(backend, owner, task_id, verified):
    """Legacy claim release; use finish() to record immutable completion."""
    if type(task_id) is not int or task_id not in verified:
        raise ValueError("completion not verified")
    data, token, tasks, by_id = _read(backend)
    key = str(task_id)
    if key not in by_id:
        raise ValueError("unknown task")
    claims = data["claims"]
    if key not in claims:
        return False
    if claims[key] != owner:
        raise ValueError("owner mismatch")
    if data["version"] == 2:
        raise ValueError("use finish for version 2 completion")
    del claims[key]
    backend.cas(token, _encode(data))
    return True


def finish(backend, owner, task_id, head_sha, verified):
    """Atomically record verified SHA and completion, releasing its claim.

    Returns True for a new completion, False for a matching replay.  On
    uncertain write outcomes, callers must reread; never blindly retry CAS.
    """
    if (type(task_id) is not int or task_id not in verified or
        type(owner) is not str or not owner.strip() or
        type(head_sha) is not str or not SHA.fullmatch(head_sha)):
        raise ValueError("verified task, owner and exact head SHA required")
    data, token, tasks, by_id = _read(backend)
    key = str(task_id)
    if key not in by_id:
        raise ValueError("unknown task")
    expected = {"owner": owner, "head_sha": head_sha}
    completed = data.get("completed", {})
    if key in completed:
        if completed[key] != expected:
            raise ValueError("completion evidence mismatch")
        return False
    if data["claims"].get(key) != owner:
        raise ValueError("task not owned by caller")
    # Upgrade legacy snapshots only when both changes can be persisted together.
    data["version"] = 2
    data["completed"] = completed
    completed[key] = expected
    del data["claims"][key]
    backend.cas(token, _encode(data))
    return True
