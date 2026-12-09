import os
from pathlib import Path
import sys
import tempfile
import threading
import unittest
from resource_controller import run,linux_cpu_percent
from resource_policy import Policy

class ControllerTests(unittest.TestCase):
    def test_cpu_conversion(self):
        self.assertEqual(linux_cpu_percent(50,8),400)
        with self.assertRaises(ValueError):
            linux_cpu_percent(50,0)

    def test_pre_cancel(self):
        event=threading.Event()
        event.set()
        self.assertEqual(run([],None,Policy(1024,50,8,10),event)["status"],"cancelled")

    @unittest.skipUnless(sys.platform=="win32" or (sys.platform=="linux" and os.environ.get("DRM_TEST_CGROUP_PARENT")),"bounded backend required")
    def test_real_log_and_timeout(self):
        parent=os.environ.get("DRM_TEST_CGROUP_PARENT")
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/"executor.log"
            with path.open("wb") as stream:
                result=run([sys.executable,"-c","print('bounded-marker',flush=True)"],d,Policy(512*1024*1024,50,16,20),threading.Event(),parent,stream=stream)
            self.assertEqual(result["status"],"passed")
            self.assertIn(b"bounded-marker",path.read_bytes())
            result=run([sys.executable,"-c","import time; time.sleep(60)"],d,Policy(512*1024*1024,50,16,1),threading.Event(),parent)
            self.assertEqual(result["status"],"timeout")
