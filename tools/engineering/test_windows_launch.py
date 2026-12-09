import os
import sys
import threading
import unittest
from windows_launch import run

@unittest.skipUnless(os.name=="nt","Windows only")
class WindowsLaunchTests(unittest.TestCase):
    def test_completion_and_timeout(self):
        cancel=threading.Event()
        def invoke(code,timeout):
            return run([sys.executable,"-c",code],None,timeout,cancel,512*1024*1024,50,8)["status"]
        self.assertEqual(invoke("pass",10),"passed")
        self.assertEqual(invoke("import time; time.sleep(30)",.3),"timeout")
        cancel.set()
        self.assertEqual(invoke("pass",10),"cancelled")

    def test_descendant_terminated_on_timeout(self):
        import tempfile
        import time
        import ctypes
        from ctypes import wintypes
        from pathlib import Path
        import _winapi
        with tempfile.TemporaryDirectory() as d:
            marker=Path(d)/"child.pid"
            code="import subprocess,sys,time,pathlib; p=subprocess.Popen([sys.executable,'-c','import time; time.sleep(60)']); pathlib.Path(sys.argv[1]).write_text(str(p.pid)); time.sleep(60)"
            cancel=threading.Event()
            result=run([sys.executable,"-c",code,str(marker)],None,5,cancel,512*1024*1024,50,8)
            self.assertEqual(result["status"],"timeout")
            self.assertTrue(marker.exists(),"descendant did not start")
            pid=int(marker.read_text())
            k=ctypes.WinDLL("kernel32",use_last_error=True)
            k.OpenProcess.argtypes=[wintypes.DWORD,wintypes.BOOL,wintypes.DWORD]
            k.OpenProcess.restype=wintypes.HANDLE
            handle=k.OpenProcess(0x00100000,False,pid)
            if not handle:
                self.assertEqual(ctypes.get_last_error(),87)
                return
            try:
                self.assertEqual(_winapi.WaitForSingleObject(handle,5000),0,"descendant survived job close")
            finally:
                _winapi.CloseHandle(handle)
