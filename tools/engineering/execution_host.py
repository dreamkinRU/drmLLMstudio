"""Trusted in-process host for engineering clients; no network listener."""
import threading
import copy
from concurrent.futures import ThreadPoolExecutor, wait
import math
from execution_authorization import Authorization, Principal
from mcp_bridge import Session, bounded_executor
from task_dag import layers

class ExecutionHost:
    def __init__(self, repo, output, policy, workers=2, cgroup_parent=None, *, isolated=False):
        self._authorization = Authorization()
        self._principal = Principal("local-host")
        self._session = Session(self._authorization, self._principal,
            bounded_executor(repo, output, policy, workers, cgroup_parent, isolated=isolated))
        self._pool = ThreadPoolExecutor(max_workers=1)
        self._lock = threading.Lock()
        self._pending = None
        self._pending_id = None
        self._cancel = None
        self._closed = False

    def approve(self, plan, ttl=60):
        """Call only after explicit approval in the trusted host UI."""
        plan = copy.deepcopy(plan)
        layers(plan)
        scope = sorted({row["request"]["task"] for row in plan["tasks"]})
        with self._lock:
            if self._closed:
                raise RuntimeError("host closed")
            return self._authorization.approve(self._principal, plan, scope, ttl)

    def dispatch(self, message):
        """Return a Future for execution, immediate response for control."""
        message = copy.deepcopy(message)
        with self._lock:
            if self._closed:
                raise RuntimeError("host closed")
            params = message.get("params") if isinstance(message, dict) else None
            if (isinstance(params, dict) and message.get("jsonrpc") == "2.0"
                    and type(message.get("id")) in (str, int)
                    and message.get("method") == "tools/call"
                    and params.get("name") == "execute_plan"):
                if self._pending is not None and not self._pending.done():
                    return {"jsonrpc":"2.0","id":message.get("id"),
                            "error":{"code":-32000,"message":"Host busy"}}
                cancel = threading.Event()
                pending = self._pool.submit(self._session.dispatch, message, cancel)
                self._pending_id = message.get("id")
                self._cancel = cancel
                self._pending = pending
                return pending
            if (isinstance(params, dict) and message.get("jsonrpc") == "2.0"
                    and message.get("method") == "notifications/cancelled"
                    and "id" not in message and self._cancel is not None
                    and self._pending is not None and not self._pending.done()
                    and type(params.get("requestId")) in (str, int)
                    and params.get("requestId") == self._pending_id):
                self._cancel.set()
            return self._session.dispatch(message)

    def close(self, timeout=5.0):
        """Reject new work and request cancellation; return False if still running.
        A non-cooperative thread cannot be killed by this in-process host.
        """
        if type(timeout) not in (int, float) or timeout < 0 or timeout > threading.TIMEOUT_MAX or not math.isfinite(timeout):
            raise ValueError("invalid shutdown timeout")
        with self._lock:
            try:
                if not self._closed:
                    self._closed = True
                    if self._cancel is not None:
                        self._cancel.set()
                    self._session.close()
                pending = self._pending
            finally:
                self._pool.shutdown(wait=False, cancel_futures=True)
        if pending is None or pending.done():
            return True
        # Wait for completion without re-raising the worker's exception.
        done, _ = wait([pending], timeout=timeout)
        return pending in done or pending.done()
