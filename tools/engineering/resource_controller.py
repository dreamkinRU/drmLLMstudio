"""Opt-in bounded execution; trusted local workloads only."""
import os
import subprocess
import time
from resource_policy import backend,Policy

def linux_cpu_percent(percent,logical_cpus):
    if type(logical_cpus) is not int or logical_cpus<1:
        raise ValueError("CPU count unavailable")
    return percent*logical_cpus

def run(command,cwd,policy,cancel,cgroup_parent=None,stream=None):
    if not isinstance(policy,Policy):
        raise TypeError("resource policy required")
    if cancel.is_set():
        return {"status":"cancelled","exit_code":None}
    if backend()=="windows-job":
        from windows_launch import run as launch
        return launch(command,cwd,policy.timeout_seconds,cancel,policy.memory_bytes,policy.cpu_percent,policy.max_processes,stream=stream)
    from cgroup_limits import scope,wrapped_command
    if not cgroup_parent:
        raise ValueError("explicit delegated cgroup required")
    quota=linux_cpu_percent(policy.cpu_percent,len(os.sched_getaffinity(0)))
    with scope(cgroup_parent,policy.memory_bytes,quota,policy.max_processes) as group:
        p=subprocess.Popen(wrapped_command(group,command),cwd=cwd,stdout=stream,stderr=subprocess.STDOUT if stream is not None else None)
        try:
            deadline=time.monotonic()+policy.timeout_seconds
            while True:
                if cancel.is_set():
                    return {"status":"cancelled","exit_code":None}
                if time.monotonic()>=deadline:
                    return {"status":"timeout","exit_code":None}
                code=p.poll()
                if code is not None:
                    return {"status":"passed" if code==0 else "failed","exit_code":code}
                cancel.wait(.05)
        finally:
            # Kill the direct child even if it has not yet joined the group.
            if p.poll() is None:
                p.kill()
            (group/"cgroup.kill").write_text("1")
            p.wait(timeout=10)
