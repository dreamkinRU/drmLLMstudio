"""D1-37 CAS Retry: recover a claim after write conflicts or lost responses.

Pure orchestration over a CAS backend (read/write callables). Every retry
reloads first and verifies own session and a single-slot delta via the
guard; a lost response is resolved by finding the confirmed own CLAIMED
slot; a 409 never overwrites foreign state; no force, no blind merge.
"""
import copy


class Conflict(Exception):
    """Backend rejected the write because expected_sha is stale."""


def _own_claimed(state, session):
    return [k for k, v in state.get("slots", {}).items()
            if v.get("session") == session and v.get("status") == "CLAIMED"]


def claim_with_retry(read, write, session, max_attempts=3, guard=None):
    """Return (key, state) of the confirmed own CLAIMED slot.

    read() -> (expected_sha, state); write(expected_sha, new_state) -> new_sha
    or raises Conflict / TimeoutError (lost response). guard, when given, is
    guard(expected_sha, before, after) and must raise on any foreign delta.
    """
    if not session:
        raise ValueError("session required")
    for _ in range(max_attempts):
        expected_sha, state = read()
        own = _own_claimed(state, session)
        if own:
            return own[0], state
        open_keys = [k for k, v in state.get("slots", {}).items() if v.get("status") == "OPEN"]
        if not open_keys:
            raise RuntimeError("queue full")
        key = open_keys[0]
        new = copy.deepcopy(state)
        new["slots"][key] = {"status": "CLAIMED", "session": session, "commit": "", "report": ""}
        if guard is not None:
            guard(expected_sha, state, new)
        try:
            write(expected_sha, new)
        except Conflict:
            continue
        except TimeoutError:
            continue
        confirmed_sha, confirmed = read()
        if _own_claimed(confirmed, session):
            return _own_claimed(confirmed, session)[0], confirmed
        raise RuntimeError("write not confirmed")
    raise RuntimeError(f"contention: {max_attempts} attempts exhausted")
