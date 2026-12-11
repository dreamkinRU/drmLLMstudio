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

def _identity(owner, now):
    if type(owner) is not str or not owner.strip() or type(now) is not int or now < 0:
        raise ValueError("invalid identity or clock")

def _ttl(ttl):
    if type(ttl) is not int or not 1 <= ttl <= 3600:
        raise ValueError("invalid ttl")

def acquire(current, owner, now, ttl):
    _identity(owner, now)
    _ttl(ttl)
    if not owner or not 1 <= ttl <= 3600:
        raise ValueError("invalid lease")
    if current is not None and current.expires > now:
        raise ValueError("occupied")
    return Lease(owner, 1 if current is None else current.fence + 1, now + ttl)

def validate(current, owner, fence, now):
    _identity(owner, now)
    if type(fence) is not int or fence < 1:
        raise ValueError("invalid fence")
    if current is None or current.owner != owner or current.fence != fence or current.expires <= now:
        raise ValueError("stale lease")

def renew(current, owner, fence, now, ttl):
    validate(current, owner, fence, now)
    _ttl(ttl)
    if not 1 <= ttl <= 3600:
        raise ValueError("invalid ttl")
    return Lease(owner, fence, now + ttl)

def release(current, owner, fence, now):
    validate(current, owner, fence, now)
    return Lease(owner, fence, now)

def version_key(version):
    if type(version) is not str or not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-rc\.[1-9][0-9]*)?", version):
        raise ValueError("invalid version")
    return "version/" + version
