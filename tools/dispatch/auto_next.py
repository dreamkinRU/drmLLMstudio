"""D1-35 Auto Next: pure proposal of the next OPEN across ACTIVE CAS sources.

After a successful REVIEW/BLOCKED the worker calls next_open() and may claim
the proposed card only with a fresh session via its own CAS. This module never
launches chats/agents and never claims on behalf of another worker. Foreign
slots, GATED and REVIEW_ONLY sources are ignored; an unreadable source is
reported as UNKNOWN, never as EMPTY.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "engineering"))
from dispatch_next import choose


def next_open(sources, session):
    """Return (proposal, unknown) for all ACTIVE CAS sources.

    sources: iterable of dicts with id, type, stage, priority, plan, state
    (state None or invalid => that source is UNKNOWN). proposal is
    {"source", "task", "base"} or None when no OPEN card exists.
    """
    if not isinstance(session, str) or not session:
        raise ValueError("session must be nonempty")
    active, unknown = [], []
    for s in sources:
        if s.get("type") != "cas" or s.get("stage") != "ACTIVE":
            continue
        plan, state = s.get("plan"), s.get("state")
        if not isinstance(plan, dict) or not isinstance(state, dict):
            unknown.append(s.get("id"))
            continue
        try:
            choose(plan, state, session, "*")
        except ValueError:
            unknown.append(s.get("id"))
            continue
        active.append(s)
    active.sort(key=lambda s: (s.get("priority", 0), str(s.get("id"))))
    for s in active:
        plan, state = s["plan"], s["state"]
        held = choose(plan, state, session, "*")
        if held is not None:
            return {"source": s["id"], "task": held, "base": plan.get("base")}, unknown
        for card in plan.get("cards", []):
            slot = state["slots"].get(card.get("id"))
            if slot is not None and slot.get("status") == "OPEN":
                return {"source": s["id"], "task": card["id"], "base": plan.get("base")}, unknown
    return None, unknown
