import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from process_supervisor import supervise, UncertainExecution


def spawn_descendant(marker, group, cancel):
    command = [sys.executable, "-c", "import time; time.sleep(120)"]
    if group is not None:
        from cgroup_limits import wrapped_command
        command = wrapped_command(group, command)
    child = subprocess.Popen(command)
    if group is not None:
        deadline = time.monotonic() + 10
        while str(child.pid) not in (Path(group) / "cgroup.procs").read_text().split():
            if child.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError("descendant did not join cgroup")
            time.sleep(0.05)
    Path(marker).write_text(str(child.pid))
    while True:
        time.sleep(0.1)


def cancel_when_ready(marker, cancel):
    deadline = time.monotonic() + 15
    while not Path(marker).exists() and time.monotonic() < deadline:
        time.sleep(0.05)
    cancel.set()


class TreeTests(unittest.TestCase):
    @unittest.skipUnless(os.name == "nt", "Windows only")
    def test_windows_descendant_terminated(self):
        import ctypes as c
        from ctypes import wintypes as w
        k = c.WinDLL("kernel32", use_last_error=True)
        k.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]
        k.OpenProcess.restype = w.HANDLE
        k.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
        k.CloseHandle.argtypes = [w.HANDLE]
        with tempfile.TemporaryDirectory() as root:
            marker = Path(root) / "pid"
            cancel = threading.Event()
            handles = []
            def watch():
                deadline = time.monotonic() + 15
                while time.monotonic() < deadline:
                    try:
                        pid = int(marker.read_text())
                    except (OSError, ValueError):
                        time.sleep(0.05)
                        continue
                    handles.append(k.OpenProcess(0x100000, False, pid))
                    break
                cancel.set()
            watcher = threading.Thread(target=watch)
            watcher.start()
            try:
                with self.assertRaises(UncertainExecution):
                    supervise(spawn_descendant, (marker, None), cancel, grace=0.2, timeout=20)
            finally:
                watcher.join()
                for handle in handles:
                    if handle:
                        self.addCleanup(k.CloseHandle, handle)
            self.assertTrue(handles and handles[0], "descendant was not observed alive")
            self.assertEqual(k.WaitForSingleObject(handles[0], 5000), 0)

    @unittest.skipUnless(sys.platform == "linux", "Linux only")
    def test_linux_descendant_terminated(self):
        parent = os.environ.get("DRM_TEST_CGROUP_PARENT")
        if not parent:
            self.skipTest("delegated cgroup required")
        from supervisor_cgroup import execution_scope
        with tempfile.TemporaryDirectory() as root:
            marker = Path(root) / "pid"
            cancel = threading.Event()
            watcher = threading.Thread(target=cancel_when_ready, args=(marker, cancel))
            with execution_scope(parent) as group:
                leaf = group / "workload"
                leaf.mkdir()
                watcher.start()
                try:
                    with self.assertRaises(UncertainExecution):
                        supervise(spawn_descendant, (marker, leaf), cancel, grace=0.2, timeout=20)
                finally:
                    watcher.join()
                self.assertTrue(marker.exists())
            self.assertFalse(group.exists())
            pid = int(marker.read_text())
            stat = Path("/proc") / str(pid) / "stat"
            try:
                state = stat.read_text().rsplit(")", 1)[1].split()[0]
            except FileNotFoundError:
                return
            self.assertEqual(state, "Z")
