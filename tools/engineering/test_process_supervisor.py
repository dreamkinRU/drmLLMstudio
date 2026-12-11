import os
import threading
import time
import unittest
from process_supervisor import supervise, UncertainExecution


def in_windows_job(cancel):
    import ctypes as c
    from ctypes import wintypes as w
    k = c.WinDLL("kernel32", use_last_error=True)
    k.GetCurrentProcess.restype = w.HANDLE
    k.IsProcessInJob.argtypes = [w.HANDLE, w.HANDLE, c.POINTER(w.BOOL)]
    result = w.BOOL()
    if not k.IsProcessInJob(k.GetCurrentProcess(), None, c.byref(result)):
        raise c.WinError(c.get_last_error())
    return bool(result.value)


def identify(cancel):
    return {"pid": os.getpid()}


def hang(cancel):
    while True:
        time.sleep(0.1)


def cooperative(cancel):
    cancel.wait()
    return {"status": "cancelled"}


def abrupt_exit(cancel):
    os._exit(7)


class SupervisorTests(unittest.TestCase):
    def test_separate_process(self):
        self.assertNotEqual(supervise(identify, (), threading.Event())["pid"], os.getpid())

    def test_pre_cancel(self):
        cancel = threading.Event()
        cancel.set()
        self.assertEqual(supervise(identify, (), cancel)["status"], "cancelled")

    def test_forced_stop(self):
        cancel = threading.Event()
        timer = threading.Timer(0.5, cancel.set)
        timer.start()
        try:
            with self.assertRaises(UncertainExecution):
                supervise(hang, (), cancel, grace=0.1)
        finally:
            timer.cancel()
            timer.join()

    def test_abrupt_exit(self):
        with self.assertRaises(UncertainExecution):
            supervise(abrupt_exit, (), threading.Event())

    def test_deadline(self):
        with self.assertRaises(UncertainExecution):
            supervise(hang, (), threading.Event(), timeout=0.2, grace=0.1)

    def test_invalid_deadlines(self):
        for value in (0, -1, float("nan"), 10**1000, True):
            with self.assertRaises(ValueError):
                supervise(identify, (), threading.Event(), timeout=value)

    def test_recovery_directory(self):
        from unittest.mock import patch
        from pathlib import Path
        from process_supervisor import run_plan
        with patch("orchestrator.run", return_value=({"valid": True}, Path("plan-test"))):
            result = run_plan(None, None, None, 1, None, {}, threading.Event())
        self.assertEqual(result["recovery_directory"], "plan-test")

    def test_cooperative_deadline(self):
        result = supervise(cooperative, (), threading.Event(), timeout=0.2, grace=5)
        self.assertEqual(result["status"], "cancelled")

    @unittest.skipUnless(os.name == "nt", "Windows only")
    def test_windows_job_membership(self):
        self.assertTrue(supervise(in_windows_job, (), threading.Event()))
