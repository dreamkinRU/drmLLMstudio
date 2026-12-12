"""Process-local, host-owned single-use execution approvals."""
import hashlib
import json
import secrets
import threading
import time
import math
import logging
from dataclasses import dataclass

def canonical(plan):
    if not isinstance(plan, dict):
        raise ValueError("plan must be an object")
    return json.dumps(plan, sort_keys=True, separators=(",", ":"), allow_nan=False).encode("utf-8")

def scope_key(scope):
    if not isinstance(scope, (list, tuple)) or not scope or any(type(x) is not str or not x for x in scope):
        raise ValueError("invalid scope")
    if len(set(scope)) != len(scope):
        raise ValueError("duplicate scope")
    return tuple(sorted(scope))

@dataclass(frozen=True)
class Principal:
    identity: str

@dataclass(frozen=True)
class Approval:
    principal: Principal
    digest: str
    scope: tuple
    expires: float

class Authorization:
    """Only trusted host code may construct principals and issue approvals.

    Never expose approve() or principal construction through a remote request.
    Approvals are intentionally invalidated on process restart.
    """
    def __init__(self, clock=time.monotonic):
        self._clock = clock
        self._lock = threading.Lock()
        self._pending = {}

    def approve(self, principal, plan, scope, ttl=60):
        if type(principal) is not Principal or type(principal.identity) is not str or not principal.identity:
            raise ValueError("invalid principal")
        if type(ttl) not in (int, float) or not 0 < ttl <= 3600 or not math.isfinite(ttl):
            raise ValueError("invalid TTL")
        digest = hashlib.sha256(canonical(plan)).hexdigest()
        scope = scope_key(scope)
        with self._lock:
            now = self._clock()
            self._pending = {k:v for k,v in self._pending.items() if v.expires > now}
            if len(self._pending) >= 4096:
                raise RuntimeError("approval capacity exceeded")
            token = secrets.token_urlsafe(32)
            self._pending[token] = Approval(principal, digest, scope, now + ttl)
            return token

    def redeem(self, principal, token, plan, scope):
        """Audit decisions without recording credentials or request contents."""
        try:
            approved = self._redeem(principal, token, plan, scope)
        except PermissionError:
            self._audit("warning", "execution authorization denied")
            raise
        self._audit("info", "execution authorization redeemed")
        return approved

    @staticmethod
    def _audit(level, message):
        try:
            getattr(logging.getLogger(__name__), level)(message)
        except Exception:
            pass  # Audit sink failure must not change authorization decisions.

    def _redeem(self, principal, token, plan, scope):
        """Return a detached approved plan or deny; never log tokens."""
        try:
            if type(principal) is not Principal or type(token) is not str:
                raise ValueError()
            raw = canonical(plan)
            digest = hashlib.sha256(raw).hexdigest()
            scope = scope_key(scope)
        except (ValueError, TypeError, RecursionError, OverflowError):
            raise PermissionError("execution denied") from None
        with self._lock:
            approval = self._pending.get(token)
            if approval is None:
                raise PermissionError("execution denied")
            if self._clock() >= approval.expires:
                del self._pending[token]
                raise PermissionError("execution denied")
            if approval.principal is not principal or approval.digest != digest or approval.scope != scope:
                raise PermissionError("execution denied")
            del self._pending[token]
        return json.loads(raw)
