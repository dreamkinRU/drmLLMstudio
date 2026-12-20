"""D1-38 REPORT→Auto Next: link a confirmed report to the next proposal.

Only after the session's own slot is confirmed REVIEW/BLOCKED in a live
ACTIVE source does this re-read the global registry/state and propose the
next OPEN with exact source/base. A stale or failed REPORT yields no
proposal. The next claim still requires a fresh session; foreign slots are
never taken. Pure; no I/O, no mutation. Self-contained: only the approved
D1-01 dispatch_next.choose from the wave base is reused.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "engineering"))
from dispatch_next import choose

_TERMINAL = {"REVIEW", "BLOCKED"}


def after_report(registry, load, session):
    """Return {"status", "proposal", "unknown"}.

    load(source) -> (plan, state) for ACTIVE CAS sources. status is
    "next" (proposal set), "none" (no OPEN anywhere), or "stale" (the
    session has no confirmed REVIEW/BLOCKED, so nothing is proposed).
    """
    if not isinstance(session, str) or not session:
        raise ValueError("session must be nonempty")
    if not isinstance(registry, dict) or not isinstance(registry.get("sources"), list):
        raise ValueError("registry must contain a sources list")
    unknown, active = [], []
    for s in registry["sources"]:
        if s.get("type") != "cas" or s.get("stage") != "ACTIVE":
            continue
        try:
            plan, state = load(s)
            choose(plan, state, session, "*")
        except Exception:
            unknown.append(s.get("id"))
            continue
        active.append((s, plan, state))
    confirmed = any(
        slot.get("session") == session and slot.get("status") in _TERMINAL
        for _, _, state in active for slot in state["slots"].values())
    if not confirmed:
        return {"status": "stale", "proposal": None, "unknown": unknown}
    active.sort(key=lambda item: (item[0].get("priority", 0), str(item[0].get("id"))))
    for s, plan, state in active:
        held = choose(plan, state, session, "*")
        if held is not None:
            return {"status": "next",
                    "proposal": {"source": s["id"], "task": held, "base": plan.get("base"),
                                 "ref": s.get("state_ref")},
                    "unknown": unknown}
        for card in plan.get("cards", []):
            slot = state["slots"].get(card.get("id"))
            if slot is not None and slot.get("status") == "OPEN":
                return {"status": "next",
                        "proposal": {"source": s["id"], "task": card["id"], "base": plan.get("base"),
                                     "ref": s.get("state_ref")},
                        "unknown": unknown}
    return {"status": "none", "proposal": None, "unknown": unknown}
