"""Remote storage boundary. Backend must atomically compare the blob token."""
import json
from dataclasses import asdict
from agent_resume import Checkpoint

def encode(state):
    return json.dumps(asdict(state), sort_keys=True, separators=(",", ":")) + "\n"

def decode(raw):
    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate key")
            result[key] = value
        return result
    data = json.loads(raw, object_pairs_hook=unique)
    if not isinstance(data, dict) or set(data) != {
        "task", "head", "revision", "pending", "completed"
    } or not isinstance(data["completed"], list):
        raise ValueError("invalid checkpoint schema")
    data["completed"] = tuple(data["completed"])
    return Checkpoint(**data)

def transition(backend, expected_revision, change):
    """Backend read returns (raw, token); cas must reject stale tokens.

    An uncertain write is propagated, never retried automatically.
    """
    raw, token = backend.read()
    before = decode(raw)
    before._check(expected_revision)
    after = change(before)
    if after == before:
        return before
    if after.task != before.task or after.revision != before.revision + 1:
        raise ValueError("invalid transition")
    backend.cas(token, encode(after))
    return after
