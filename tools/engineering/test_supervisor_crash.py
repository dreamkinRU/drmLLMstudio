import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from supervisor_inspect import inspect_pending
from supervisor_guard import guarded_execute
from process_supervisor import UncertainExecution


class CrashTests(unittest.TestCase):
    def test_owner_crash_preserves_admission(self):
        with tempfile.TemporaryDirectory() as root:
            script = """
import os, sys
from supervisor_guard import guarded_execute
guarded_execute(sys.argv[1], lambda: os._exit(17), evidence={"revision": "fixture"})
"""
            child = subprocess.run([sys.executable, "-c", script, root],
                                   cwd=Path(__file__).resolve().parent, timeout=30)
            self.assertEqual(child.returncode, 17)
            state = inspect_pending(root)
            self.assertEqual(state["status"], "recovery_required")
            self.assertEqual(state["admission_evidence"], {"revision": "fixture"})
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, lambda: self.fail("unexpected retry"))
