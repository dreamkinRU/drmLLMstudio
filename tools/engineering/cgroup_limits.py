"""Trusted Linux delegated cgroup v2 scope; requires administrator setup."""
from contextlib import contextmanager
from pathlib import Path
import sys
import time
import uuid

@contextmanager
def scope(parent, memory_bytes, cpu_percent, max_processes):
    if sys.platform!="linux":
        raise NotImplementedError("Linux only")
    for value in (memory_bytes,cpu_percent,max_processes):
        if type(value) is not int or value<=0:
            raise ValueError("invalid resource limit")
    parent=Path(parent).resolve(strict=True)
    if not (parent/"cgroup.controllers").is_file():
        raise ValueError("cgroup v2 delegation required")
    group=parent/("drm-"+uuid.uuid4().hex)
    group.mkdir()
    try:
        for name,value in (("memory.max",str(memory_bytes)),("memory.swap.max","0"),("cpu.max",f"{cpu_percent*1000} 100000"),("pids.max",str(max_processes))):
            (group/name).write_text(value)
        if not (group/"cgroup.kill").is_file():
            raise RuntimeError("cgroup.kill required")
        yield group
    finally:
        if (group/"cgroup.kill").is_file():
            (group/"cgroup.kill").write_text("1")
        deadline=time.monotonic()+10
        while True:
            try:
                events = (group/"cgroup.events").read_text().splitlines()
                populated = [line.split()[1:] for line in events if line.split()[:1] == ["populated"]]
                if populated != [["0"]]:
                    raise OSError("cgroup subtree not confirmed empty")
                group.rmdir()
                break
            except OSError:
                if time.monotonic()>=deadline:
                    raise
                time.sleep(.05)

def wrapped_command(group, command):
    # Join before executing the workload, avoiding the parent-side spawn race.
    bootstrap="import os,sys; fd=os.open(sys.argv[1],os.O_WRONLY); os.write(fd,str(os.getpid()).encode()); os.close(fd); sys.exit('cgroup membership not established') if str(os.getpid()) not in open(sys.argv[1]).read().split() else None; os.execvp(sys.argv[2],sys.argv[2:])"
    return [sys.executable,"-c",bootstrap,str(Path(group)/"cgroup.procs"),*command]
