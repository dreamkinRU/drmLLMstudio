import os
import subprocess
import sys
import tempfile
import unittest
from processes import run_group

class ProcessTests(unittest.TestCase):
    def test_exit_and_timeout(self):
        with tempfile.TemporaryFile() as log:
            if os.name != "posix":
                with self.assertRaises(NotImplementedError):
                    run_group([sys.executable], ".", log, 1)
                return
            self.assertEqual(run_group([sys.executable, "-c", "raise SystemExit(7)"], ".", log, 5), 7)
            with self.assertRaises(subprocess.TimeoutExpired):
                run_group([sys.executable, "-c", "import time; time.sleep(10)"], ".", log, .2)
