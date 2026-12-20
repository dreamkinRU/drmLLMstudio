"""D1-36 Global Discovery: read-only inventory of every registered source.

Never returns a false EMPTY: an unreadable or invalid ACTIVE source is
reported as UNKNOWN. Issues are discovery-only. Selection is by registry
priority; `profile` on cards is advisory. No mutation, no I/O, no
coordination changes, no rights bypass.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "engineering"))
from dispatch_next import choose

_PROBE = "discovery-probe"


def discover(registry, load):
    """Return {"candidates", "unknown", "discovery_only", "inactive"}.

    registry: parsed REGISTRY.json. load(source) -> (plan, state) or raises.
    candidates: OPEN cards of ACTIVE CAS sources as
    {"source", "task", "base", "priority"}, sorted by (priority, source, order).
    """
    if not isinstance(registry, dict) or not isinstance(registry.get("sources"), list):
        raise ValueError("registry must contain a sources list")
    candidates, unknown, discovery_only, inactive = [], [], [], []
    for s in registry["sources"]:
        sid = s.get("id")
        if s.get("type") == "issues":
            discovery_only.append(sid)
            continue
        if s.get("type") != "cas" or s.get("stage") != "ACTIVE":
            inactive.append(sid)
            continue
        try:
            plan, state = load(s)
            choose(plan, state, _PROBE, "*")
            for order, card in enumerate(plan.get("cards", [])):
                slot = state["slots"].get(card.get("id"))
                if slot is not None and slot.get("status") == "OPEN":
                    candidates.append({"source": sid, "task": card["id"], "base": plan.get("base"),
                                       "priority": s.get("priority", 0), "order": order})
        except Exception:
            unknown.append(sid)
    candidates.sort(key=lambda c: (c["priority"], str(c["source"]), c["order"]))
    return {"candidates": candidates, "unknown": unknown,
            "discovery_only": discovery_only, "inactive": inactive}
