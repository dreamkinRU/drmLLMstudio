"""CAS ledger over a trusted, append-only Git ref.

Backend read returns (revision, JSON document); compare_and_swap must atomically
advance that same ref from revision to a child commit containing the document.
Publication here records an intent, not permission to write another Git ref.
"""
import json
from dataclasses import asdict
from agent_lease import Lease, acquire, renew, release, validate


class Conflict(RuntimeError):
    pass


class CasLedger:
    def __init__(self, backend):
        self.backend = backend

    def _change(self, key, transition):
        if type(key) is not str or not key.strip():
            raise ValueError("invalid key")
        revision, raw = self.backend.read()
        state = json.loads(raw)
        if state.get("schema") != 1:
            raise ValueError("unknown ledger schema")
        leases = state["leases"]
        current = Lease(**leases[key]) if key in leases else None
        result = transition(state, current)
        if not self.backend.compare_and_swap(
            revision, json.dumps(state, sort_keys=True, separators=(",", ":"))
        ):
            raise Conflict("ledger advanced; reread before retry")
        return result

    def _lease(self, key, operation, *args):
        def transition(state, current):
            result = operation(current, *args)
            state["leases"][key] = asdict(result)
            return result
        return self._change(key, transition)

    def acquire(self, key, owner, now, ttl):
        return self._lease(key, acquire, owner, now, ttl)

    def renew(self, key, owner, fence, now, ttl):
        return self._lease(key, renew, owner, fence, now, ttl)

    def release(self, key, owner, fence, now):
        return self._lease(key, release, owner, fence, now)

    def record_publication(self, key, owner, fence, now, commit):
        import re
        if type(commit) is not str or not re.fullmatch(r"[0-9a-f]{40}", commit):
            raise ValueError("invalid commit")
        def transition(state, current):
            validate(current, owner, fence, now)
            state["publications"][key] = {"owner": owner, "fence": fence, "commit": commit}
            return commit
        return self._change(key, transition)
