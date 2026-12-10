"""Launch trusted commands in a Windows Job Object before any workload runs."""
import os
import subprocess
import time
from windows_job import job

def run(command,cwd,timeout,cancel,memory_bytes,cpu_percent,max_processes,stream=None):
    if os.name!="nt":
        raise NotImplementedError("Windows only")
    import ctypes as c
    from ctypes import wintypes as w
    import _winapi
    import math
    if not math.isfinite(timeout) or timeout<=0:
        raise ValueError("invalid timeout")
    if cancel.is_set():
        return {"status":"cancelled","exit_code":None}
    k=c.WinDLL("kernel32",use_last_error=True)
    k.ResumeThread.argtypes=[w.HANDLE]
    k.ResumeThread.restype=w.DWORD
    if stream is not None:
        # Use a trusted Python bootstrap to redirect inside the suspended job,
        # avoiding inheritable handles in the multithreaded parent.
        import sys
        logpath=os.fspath(stream.name)
        bootstrap="import os,sys,subprocess; f=open(sys.argv[1],'ab',buffering=0); sys.exit(subprocess.call(sys.argv[2:],stdout=f,stderr=subprocess.STDOUT))"
        command=[sys.executable,"-c",bootstrap,logpath,*command]
    hp=ht=None
    try:
      with job(memory_bytes,cpu_percent,max_processes) as assign:
        hp,ht,pid,tid=_winapi.CreateProcess(None,subprocess.list2cmdline(command),None,None,False,4,None,os.fspath(cwd) if cwd is not None else None,subprocess.STARTUPINFO())
        try:
            try:
                assign(hp)
                if k.ResumeThread(ht)==0xffffffff:
                    raise c.WinError(c.get_last_error())
                deadline=time.monotonic()+timeout
                while True:
                    if cancel.is_set():
                        return {"status":"cancelled","exit_code":None}
                    if time.monotonic()>=deadline:
                        return {"status":"timeout","exit_code":None}
                    if _winapi.WaitForSingleObject(hp,50)==0:
                        code=_winapi.GetExitCodeProcess(hp)
                        return {"status":"passed" if code==0 else "failed","exit_code":code}
            except BaseException:
                if _winapi.WaitForSingleObject(hp,0)!=0:
                    _winapi.TerminateProcess(hp,1)
                    _winapi.WaitForSingleObject(hp,5000)
                raise
        finally:
            _winapi.CloseHandle(ht)
            ht=None
    finally:
        if hp is not None:
            try:
                if _winapi.WaitForSingleObject(hp,10000)!=0:
                    raise RuntimeError("process cleanup deadline exceeded")
            finally:
                _winapi.CloseHandle(hp)
