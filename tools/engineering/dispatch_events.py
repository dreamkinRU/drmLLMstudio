"""Validate one worker event in a W1.1 queue state delta.

This is a pure check, not authorization or an atomic Git update.
Only a coordinator can decide to mark an independently accepted result DONE.
"""

import re

_SESSION = re.compile(r"[a-z0-9][a-z0-9-]{11,47}")
_SHA = re.compile(r"[a-f0-9]{40}")
_STATUSES = frozenset({"OPEN", "CLAIMED", "REVIEW", "BLOCKED", "DONE"})
_FIELDS = frozenset({"status", "session", "commit", "report"})


def _require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def _validate(state: dict) -> None:
    """Check all records, including unchanged slots and unique ownership."""
    _require(isinstance(state, dict) and set(state) == {"wave", "slots"}, "invalid state")
    wave, slots = state["wave"], state["slots"]
    _require(isinstance(wave, str) and bool(wave), "invalid wave")
    _require(isinstance(slots, dict) and bool(slots), "invalid slots")
    owners: set[str] = set()
    for key, slot in slots.items():
        _require(isinstance(key, str) and bool(key), "invalid slot ID")
        _require(isinstance(slot, dict) and set(slot) == _FIELDS, f"{key}: invalid slot")
        _require(all(isinstance(v, str) for v in slot.values()), f"{key}: non-string fields")
        status, owner, commit, report = (
            slot["status"], slot["session"], slot["commit"], slot["report"]
        )
        _require(status in _STATUSES, f"{key}: invalid status")
        _require(len(report) <= 900, f"{key}: oversized report")
        if status == "OPEN":
            _require(not (owner or commit or report), f"{key}: nonempty OPEN")
            continue
        _require(bool(_SESSION.fullmatch(owner)) and owner not in owners, f"{key}: invalid/duplicate session")
        owners.add(owner)
        if status in {"REVIEW", "DONE"}:
            _require(bool(_SHA.fullmatch(commit)), f"{key}: invalid result SHA")
        else:
            _require(commit == "", f"{key}: unexpected SHA")
        if status == "CLAIMED":
            _require(report == "", f"{key}: unexpected claim report")
        else:
            _require(bool(report.strip()), f"{key}: missing report")


def check(before: dict, after: dict) -> str:
    """Return the sole changed slot ID, or raise ValueError.

    Worker events are OPEN→CLAIMED and CLAIMED→REVIEW/BLOCKED only.
    Inputs are never changed; identical snapshots are not new events.
    """
    _validate(before)
    _validate(after)
    _require(before["wave"] == after["wave"], "wave changed")
    old, new = before["slots"], after["slots"]
    _require(old.keys() == new.keys(), "slot set changed")
    changes = [key for key, slot in old.items() if new[key] != slot]
    _require(len(changes) == 1, "exactly one slot must change")
    key = changes[0]
    prior, current = old[key], new[key]
    transition = prior["status"], current["status"]
    if transition == ("OPEN", "CLAIMED"):
        return key
    if transition in {("CLAIMED", "REVIEW"), ("CLAIMED", "BLOCKED")}:
        _require(prior["session"] == current["session"], f"{key}: owner changed")
        return key
    raise ValueError(f"{key}: forbidden transition {transition[0]} -> {transition[1]}")
