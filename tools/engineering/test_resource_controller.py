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

    @unittest.skipUnless(sys.platform=="win32" or (sys.platform=="linux" and os.environ.get("DRM_TEST_CGROUP_PARENT")),"bounded backend required")
    def test_running_cancellation(self):
        import time
        from concurrent.futures import ThreadPoolExecutor
        parent=os.environ.get("DRM_TEST_CGROUP_PARENT")
        event=threading.Event()
        with tempfile.TemporaryDirectory() as d:
            markers=[Path(d)/str(i) for i in range(2)]
            def worker(marker):
                code="import pathlib,sys,time; pathlib.Path(sys.argv[1]).touch(); time.sleep(60)"
                return run([sys.executable,"-c",code,str(marker)],d,Policy(512*1024*1024,50,16,30),event,parent)
            with ThreadPoolExecutor(max_workers=2) as pool:
                futures=[pool.submit(worker,m) for m in markers]
                try:
                    deadline=time.monotonic()+15
                    while not all(m.exists() for m in markers) and time.monotonic()<deadline:
                        time.sleep(.05)
                    self.assertTrue(all(m.exists() for m in markers))
                finally:
                    event.set()
                for future in futures:
                    self.assertEqual(future.result(timeout=15)["status"],"cancelled")

    @unittest.skipUnless(sys.platform=="win32" or (sys.platform=="linux" and os.environ.get("DRM_TEST_CGROUP_PARENT")),"bounded backend required")
    def test_memory_pressure(self):
        parent=os.environ.get("DRM_TEST_CGROUP_PARENT")
        # A small, bounded allocation attempt above the configured job budget.
        code="import sys; blocks=[];\ntry:\n for i in range(32): blocks.append(bytearray(8*1024*1024))\nexcept MemoryError: sys.exit(23)\nsys.exit(0)"
        result=run([sys.executable,"-c",code],None,Policy(128*1024*1024,50,16,20),threading.Event(),parent)
        self.assertEqual(result["status"],"failed")
        self.assertNotEqual(result["exit_code"],0)
