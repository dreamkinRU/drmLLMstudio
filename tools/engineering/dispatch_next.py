"""Pure W1.1 task selection; the dispatcher still owns the atomic claim."""

_STATUSES = frozenset({"OPEN", "CLAIMED", "REVIEW", "BLOCKED", "DONE"})


def choose(plan: dict, state: dict, session: str, profile: str) -> str | None:
    """Return an existing CLAIMED task or first matching OPEN slot.

    Validate the whole manifest/state pairing before returning any result.
    Do not mutate inputs, perform I/O, or authorize a claim.
    """
    if not isinstance(session, str) or not session:
        raise ValueError("session must be nonempty")
    if not isinstance(profile, str) or not profile:
        raise ValueError("profile must be nonempty")
    if not isinstance(plan, dict) or not isinstance(state, dict):
        raise ValueError("plan/state must be objects")
    wave = plan.get("wave")
    if not isinstance(wave, str) or not wave or state.get("wave") != wave:
        raise ValueError("wave mismatch")
    cards, slots = plan.get("cards"), state.get("slots")
    if not isinstance(cards, list) or not isinstance(slots, dict):
        raise ValueError("cards/slots missing")

    ids: set[str] = set()
    sessions: set[str] = set()
    held = None
    candidate = None
    for card in cards:
        if not isinstance(card, dict):
            raise ValueError("invalid card")
        key, card_profile = card.get("id"), card.get("profile")
        if not isinstance(key, str) or not key or key in ids:
            raise ValueError("duplicate or invalid card ID")
        ids.add(key)
        if not isinstance(card_profile, str) or not card_profile:
            raise ValueError(f"{key}: missing profile")
        if key not in slots or not isinstance(slots[key], dict):
            raise ValueError(f"{key}: missing slot")
        slot = slots[key]
        status, owner = slot.get("status"), slot.get("session")
        if not isinstance(status, str) or status not in _STATUSES or not isinstance(owner, str):
            raise ValueError(f"{key}: invalid slot")
        if status == "OPEN":
            if owner:
                raise ValueError(f"{key}: OPEN slot has an owner")
            if candidate is None and card_profile == profile:
                candidate = key
            continue
        if not owner or owner in sessions:
            raise ValueError(f"{key}: duplicate or missing session")
        sessions.add(owner)
        if owner == session:
            held = key, status

    if ids != slots.keys():
        raise ValueError("unexpected slot")
    if held is not None:
        key, status = held
        return key if status == "CLAIMED" else None
    return candidate
