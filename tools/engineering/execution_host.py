"""Trusted in-process host for engineering clients; no network listener."""
import threading
from concurrent.futures import ThreadPoolExecutor
from execution_authorization import Authorization, Principal
from mcp_bridge import Session, bounded_executor
from task_dag import layers

class ExecutionHost:
    def __init__(self, repo, output, policy, workers=2, cgroup_parent=None):
        self._authorization = Authorization()
        self._principal = Principal("local-host")
        self._session = Session(self._authorization, self._principal,
            bounded_executor(repo, output, policy, workers, cgroup_parent))
        self._pool = ThreadPoolExecutor(max_workers=1)
        self._lock = threading.Lock()
        self._pending = None
        self._closed = False

    def approve(self, plan, ttl=60):
        """Call only after explicit approval in the trusted host UI."""
        layers(plan)
        scope = sorted({row["request"]["task"] for row in plan["tasks"]})
        with self._lock:
            if self._closed:
                raise RuntimeError("host closed")
            return self._authorization.approve(self._principal, plan, scope, ttl)

    def dispatch(self, message):
        """Return a Future for execution, immediate response for control."""
        with self._lock:
            if self._closed:
                raise RuntimeError("host closed")
            params = message.get("params") if isinstance(message, dict) else None
            if (isinstance(params, dict) and message.get("method") == "tools/call"
                    and params.get("name") == "execute_plan"):
                if self._pending is not None and not self._pending.done():
                    return {"jsonrpc":"2.0","id":message.get("id"),
                            "error":{"code":-32000,"message":"Host busy"}}
                self._pending = self._pool.submit(self._session.dispatch, message)
                return self._pending
            return self._session.dispatch(message)

    def close(self):
        with self._lock:
            self._closed = True
            with self._session._lock:
                for event in self._session._active.values():
                    event.set()
        self._pool.shutdown(wait=True, cancel_futures=True)
