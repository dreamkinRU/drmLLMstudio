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
