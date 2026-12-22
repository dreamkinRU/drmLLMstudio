"""CAS ledger over a trusted, append-only Git ref.

Backend read returns (revision, JSON document); compare_and_swap must atomically
advance that same ref from revision to a child commit containing the document.
Publication here records an intent, not permission to write another Git ref.
"""
import json
from dataclasses import asdict
from agent_clock import wall_seconds
from agent_lease import Lease, acquire, renew, release, validate


class Conflict(RuntimeError):
    pass


class CasLedger:
    def __init__(self, backend, clock=wall_seconds):
        self.backend = backend
        self._clock = clock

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

    def acquire(self, key, owner, ttl):
        return self._lease(key, lambda current: acquire(current, owner, self._clock(), ttl))

    def renew(self, key, owner, fence, ttl):
        return self._lease(key, lambda current: renew(current, owner, fence, self._clock(), ttl))

    def release(self, key, owner, fence):
        return self._lease(key, lambda current: release(current, owner, fence, self._clock()))

    def record_publication(self, key, owner, fence, commit):
        import re
        if type(commit) is not str or not re.fullmatch(r"[0-9a-f]{40}", commit):
            raise ValueError("invalid commit")
        def transition(state, current):
            validate(current, owner, fence, self._clock())
            previous = state["publications"].get(key)
            if previous is not None:
                if previous["fence"] > fence:
                    raise ValueError("stale publication fence")
                if previous["fence"] == fence:
                    expected = {"owner": owner, "fence": fence, "commit": commit}
                    if previous != expected:
                        raise ValueError("publication fence already used")
                    return commit
            state["publications"][key] = {"owner": owner, "fence": fence, "commit": commit}
            return commit
        return self._change(key, transition)
