import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
from cgroup_limits import scope,wrapped_command

@unittest.skipUnless(sys.platform=="linux" and os.environ.get("DRM_TEST_CGROUP_PARENT"),"explicit delegated cgroup required")
class CgroupTests(unittest.TestCase):
    def test_limits_and_tree(self):
        parent=os.environ["DRM_TEST_CGROUP_PARENT"]
        with tempfile.TemporaryDirectory() as d:
            marker=Path(d)/"pid"
            code="import subprocess,sys,time,pathlib; p=subprocess.Popen([sys.executable,'-c','import time; time.sleep(60)']); pathlib.Path(sys.argv[1]).write_text(str(p.pid)); time.sleep(60)"
            with scope(parent,256*1024*1024,50,16) as group:
                self.assertEqual((group/"memory.max").read_text().strip(),str(256*1024*1024))
                self.assertEqual((group/"cpu.max").read_text().strip(),"50000 100000")
                self.assertEqual((group/"pids.max").read_text().strip(),"16")
                p=subprocess.Popen(wrapped_command(group,[sys.executable,"-c",code,str(marker)]))
                try:
                    deadline=time.monotonic()+10
                    while not marker.exists() and time.monotonic()<deadline:
                        time.sleep(.05)
                    self.assertTrue(marker.exists())
                    pid=int(marker.read_text())
                    self.assertIn(str(pid),(group/"cgroup.procs").read_text().split())
                    (group/"cgroup.kill").write_text("1")
                    p.wait(timeout=10)
                finally:
                    if p.poll() is None:
                        p.kill()
                        p.wait()
            self.assertFalse(group.exists())
