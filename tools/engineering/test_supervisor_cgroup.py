import os
from pathlib import Path
import sys
import unittest
from supervisor_cgroup import execution_scope


class SupervisorCgroupTests(unittest.TestCase):
    def test_native_scope_cleanup(self):
        parent = os.environ.get("DRM_TEST_CGROUP_PARENT")
        if sys.platform != "linux" or not parent:
            self.skipTest("delegated Linux cgroup required")
        with execution_scope(parent) as group:
            child = group / "test-child"
            child.mkdir()
            self.assertTrue((child / "memory.max").exists())
        self.assertFalse(Path(group).exists())
