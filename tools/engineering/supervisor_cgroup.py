"""Parent-owned subtree for trusted isolated orchestration."""
from contextlib import contextmanager
from pathlib import Path
import time
import uuid


@contextmanager
def execution_scope(parent):
    root = Path(parent).resolve(strict=True)
    group = root / ("drm-supervisor-" + uuid.uuid4().hex)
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
