"""Windows Job Object policy. Assignment must occur before workload starts."""
import os
import time
from contextlib import contextmanager

@contextmanager
def job(memory_bytes=None, cpu_percent=None, max_processes=None):
    if os.name!="nt":
        raise NotImplementedError("Windows only")
    containment_only = (memory_bytes, cpu_percent, max_processes) == (None, None, None)
    if not containment_only and (any(type(v) is not int or v<=0 for v in (memory_bytes,cpu_percent,max_processes)) or cpu_percent>100 or max_processes>0xffffffff):
        raise ValueError("invalid limits")
    import ctypes as c
    from ctypes import wintypes as w
    class Basic(c.Structure):
        _fields_=[("per_process",c.c_longlong),("per_job",c.c_longlong),("flags",w.DWORD),("min_ws",c.c_size_t),("max_ws",c.c_size_t),("active",w.DWORD),("affinity",c.c_size_t),("priority",w.DWORD),("scheduling",w.DWORD)]
    class IO(c.Structure):
        _fields_=[(n,c.c_ulonglong) for n in ("read_ops","write_ops","other_ops","read_bytes","write_bytes","other_bytes")]
    class Extended(c.Structure):
        _fields_=[("basic",Basic),("io",IO),("process_memory",c.c_size_t),("job_memory",c.c_size_t),("peak_process",c.c_size_t),("peak_job",c.c_size_t)]
    class CPU(c.Structure):
        _fields_=[("flags",w.DWORD),("rate",w.DWORD)]
    k=c.WinDLL("kernel32",use_last_error=True)
    k.CreateJobObjectW.argtypes=[c.c_void_p,w.LPCWSTR]
    k.CreateJobObjectW.restype=w.HANDLE
    k.SetInformationJobObject.argtypes=[w.HANDLE,c.c_int,c.c_void_p,w.DWORD]
    k.SetInformationJobObject.restype=w.BOOL
    k.AssignProcessToJobObject.argtypes=[w.HANDLE,w.HANDLE]
    k.AssignProcessToJobObject.restype=w.BOOL
    class Accounting(c.Structure):
        _fields_=[("total_user",c.c_longlong),("total_kernel",c.c_longlong),("period_user",c.c_longlong),("period_kernel",c.c_longlong),("faults",w.DWORD),("total",w.DWORD),("active",w.DWORD),("terminated",w.DWORD)]
    k.TerminateJobObject.argtypes=[w.HANDLE,w.UINT]
    k.TerminateJobObject.restype=w.BOOL
    k.QueryInformationJobObject.argtypes=[w.HANDLE,c.c_int,c.c_void_p,w.DWORD,c.c_void_p]
    k.QueryInformationJobObject.restype=w.BOOL
    k.CloseHandle.argtypes=[w.HANDLE]
    k.CloseHandle.restype=w.BOOL
    handle=k.CreateJobObjectW(None,None)
    if not handle:
        raise c.WinError(c.get_last_error())
    def check(ok):
        if not ok:
            raise c.WinError(c.get_last_error())
    try:
        limits=Extended()
        limits.basic.flags=0x2000
        if not containment_only:
            limits.basic.flags |= 0x200|0x8
            limits.basic.active=max_processes
            limits.job_memory=memory_bytes
        check(k.SetInformationJobObject(handle,9,c.byref(limits),c.sizeof(limits)))
        if not containment_only:
            cpu=CPU(0x1|0x4,cpu_percent*100)
            check(k.SetInformationJobObject(handle,15,c.byref(cpu),c.sizeof(cpu)))
        def assign(process_handle):
            check(k.AssignProcessToJobObject(handle,process_handle))
        try:
            yield assign
        finally:
            check(k.TerminateJobObject(handle,1))
            deadline=time.monotonic()+10
            while True:
                accounting=Accounting()
                check(k.QueryInformationJobObject(handle,1,c.byref(accounting),c.sizeof(accounting),None))
                if accounting.active==0:
                    break
                if time.monotonic()>=deadline:
                    raise RuntimeError("job cleanup deadline exceeded")
                time.sleep(.05)
    finally:
        check(k.CloseHandle(handle))
