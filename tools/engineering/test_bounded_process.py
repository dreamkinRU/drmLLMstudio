import os
import sys
import tempfile
import threading
import unittest
from bounded_process import run

@unittest.skipUnless(os.name=="posix","POSIX backend only")
class ProcessTests(unittest.TestCase):
    def test_statuses(self):
        with tempfile.TemporaryFile() as log:
            event=threading.Event()
            def invoke(code,timeout):
                return run([sys.executable,"-c",code],None,log,timeout,event,5,512*1024*1024)["status"]
            self.assertEqual(invoke("pass",5),"passed")
            self.assertEqual(invoke("import time; time.sleep(10)",.2),"timeout")
            event.set()
            self.assertEqual(invoke("pass",5),"cancelled")
