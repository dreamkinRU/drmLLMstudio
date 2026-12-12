"""Process-local aggregate transport measurements; no URLs, tokens or payloads."""
from contextvars import ContextVar
from contextlib import contextmanager
from time import monotonic

_active = ContextVar("collection_metrics", default=None)


class Metrics:
    def __init__(self):
        self.started = monotonic()
        self.rows = {}

    def export(self):
        return {"schema": 1, "scope": "logical transport calls",
                "elapsed_seconds": monotonic() - self.started,
                "categories": self.rows,
                "limitations": "Body bytes read by application only; redirects, HTTP headers, wire compression and internal retries not counted."}


@contextmanager
def activate(metrics):
    token = _active.set(metrics)
    try:
        yield
    finally:
        _active.reset(token)


@contextmanager
def measure(category):
    metrics = _active.get()
    if metrics is None:
        yield lambda size: None
        return
    row = metrics.rows.setdefault(category, {"calls": 0, "success": 0,
                                              "errors": 0, "body_bytes": 0,
                                              "seconds": 0.0})
    row["calls"] += 1
    started = monotonic()
    def received(size):
        row["body_bytes"] += size
    try:
        yield received
    except BaseException:
        row["errors"] += 1
        raise
    else:
        row["success"] += 1
    finally:
        row["seconds"] += monotonic() - started
