"""Pure lease transitions. Persist using a single compare-and-swap ledger.
A lease is not a GitHub write permission; publishers must enforce fencing.
"""
from dataclasses import dataclass
import re

@dataclass(frozen=True)
class Lease:
    owner: str
    fence: int
    expires: int

def acquire(current, owner, now, ttl):
    if not owner or not 1 <= ttl <= 3600:
        raise ValueError("invalid lease")
    if current is not None and current.expires > now:
        raise ValueError("occupied")
    return Lease(owner, 1 if current is None else current.fence + 1, now + ttl)

def validate(current, owner, fence, now):
    if current is None or current.owner != owner or current.fence != fence or current.expires <= now:
        raise ValueError("stale lease")

def renew(current, owner, fence, now, ttl):
    validate(current, owner, fence, now)
    if not 1 <= ttl <= 3600:
        raise ValueError("invalid ttl")
    return Lease(owner, fence, now + ttl)

def release(current, owner, fence, now):
    validate(current, owner, fence, now)
    return Lease(owner, fence, now)

def version_key(version):
    if not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-rc\.[1-9][0-9]*)?", version):
        raise ValueError("invalid version")
    return "version/" + version
