"""Parent-owned subtree for trusted isolated orchestration."""
from contextlib import contextmanager
from pathlib import Path
import time
import uuid


@contextmanager
def execution_scope(parent, execution_id=None):
    root = Path(parent).resolve(strict=True)
    group = scope_path(root, uuid.uuid4().hex if execution_id is None else execution_id)
    group.mkdir()
    try:
        if not (group / "cgroup.kill").is_file():
            raise RuntimeError("cgroup.kill required")
        controllers = set((group / "cgroup.controllers").read_text().split())
        required = {"cpu", "memory", "pids"}
        if not required <= controllers:
            raise RuntimeError("delegated controllers unavailable")
        (group / "cgroup.subtree_control").write_text("+cpu +memory +pids")
        yield group
    finally:
        if (group / "cgroup.kill").is_file():
            (group / "cgroup.kill").write_text("1")
        deadline = time.monotonic() + 10
        while True:
            try:
                for child in sorted(group.rglob("*"), key=lambda p: len(p.parts), reverse=True):
                    if child.is_dir():
                        child.rmdir()
                group.rmdir()
                break
            except OSError:
                if time.monotonic() >= deadline:
                    raise
                time.sleep(0.05)


def scope_path(parent, execution_id):
    if not isinstance(execution_id, str) or len(execution_id) != 32 or any(ch not in "0123456789abcdef" for ch in execution_id):
        raise ValueError("invalid execution identity")
    return Path(parent).resolve(strict=True) / ("drm-supervisor-" + execution_id)


def inspect_scope(parent, execution_id):
    """Read containment state; absence alone is not proof of safe recovery."""
    group = scope_path(parent, execution_id)
    if group.is_symlink():
        raise ValueError("invalid containment link")
    if not group.exists():
        return {"status": "absent"}
    events = dict(line.split() for line in (group / "cgroup.events").read_text().splitlines())
    if events.get("populated") not in ("0", "1"):
        raise ValueError("invalid containment state")
    return {"status": "present", "populated": events["populated"] == "1"}
