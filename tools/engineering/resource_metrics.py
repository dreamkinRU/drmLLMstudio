"""Child CPU accounting for a dedicated POSIX measurement process."""
import os
import time

def sample():
    if os.name != "posix":
        return {"wall_ns": time.monotonic_ns(), "child_cpu_seconds": None}
    import resource
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return {"wall_ns": time.monotonic_ns(),
            "child_cpu_seconds": usage.ru_utime + usage.ru_stime}

def delta(before, after):
    a, b = before["child_cpu_seconds"], after["child_cpu_seconds"]
    return {"wall_ms": (after["wall_ns"] - before["wall_ns"]) / 1e6,
            "child_cpu_seconds": None if a is None or b is None else b - a}
