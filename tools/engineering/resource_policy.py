"""Shared resource policy; never silently fall back to unbounded execution."""
from dataclasses import dataclass
import sys

@dataclass(frozen=True)
class Policy:
    memory_bytes:int
    cpu_percent:int
    max_processes:int
    timeout_seconds:int

    def __post_init__(self):
        if any(type(v) is not int or v<=0 for v in (self.memory_bytes,self.cpu_percent,self.max_processes,self.timeout_seconds)):
            raise ValueError("positive integer limits required")
        if self.cpu_percent>100 or self.max_processes>65535 or self.timeout_seconds>86400:
            raise ValueError("limit out of range")

def backend(platform=None):
    platform=sys.platform if platform is None else platform
    if platform=="win32":
        return "windows-job"
    if platform=="linux":
        return "cgroup-v2"
    raise NotImplementedError("no bounded execution backend")
