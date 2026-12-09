"""POSIX-only prototype. Process groups are not a security sandbox."""
import math
import os
import signal
import subprocess
import sys
import time

def run(command,cwd,stream,timeout,cancel,cpu_seconds,memory_bytes):
    if os.name!="posix":
        raise NotImplementedError("Windows Job Object backend required")
    if not math.isfinite(timeout) or timeout<=0 or type(cpu_seconds) is not int or cpu_seconds<=0 or type(memory_bytes) is not int or memory_bytes<=0:
        raise ValueError("invalid limits")
    if cancel.is_set():
        return {"status":"cancelled","exit_code":None}
    # Apply limits in a fresh interpreter, avoiding preexec_fn in threaded callers.
    bootstrap="import os,resource,sys; c=int(sys.argv[1]); m=int(sys.argv[2]); resource.setrlimit(resource.RLIMIT_CPU,(c,c)); resource.setrlimit(resource.RLIMIT_AS,(m,m)); os.execvp(sys.argv[3],sys.argv[3:])"
    start=time.monotonic()
    p=subprocess.Popen([sys.executable,"-c",bootstrap,str(cpu_seconds),str(memory_bytes),*command],cwd=cwd,stdout=stream,stderr=subprocess.STDOUT,start_new_session=True)
    try:
        while True:
            if cancel.is_set():
                return {"status":"cancelled","exit_code":None}
            if time.monotonic()-start>=timeout:
                return {"status":"timeout","exit_code":None}
            code=p.poll()
            if code is not None:
                return {"status":"passed" if code==0 else "failed","exit_code":code}
            cancel.wait(.05)
    finally:
        try:
            os.killpg(p.pid,signal.SIGKILL)
        except ProcessLookupError:
            pass
        p.wait()
