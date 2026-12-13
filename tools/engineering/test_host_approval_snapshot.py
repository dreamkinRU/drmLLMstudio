import threading
import unittest
from unittest.mock import Mock, patch
from execution_host import ExecutionHost


class ApprovalSnapshotTests(unittest.TestCase):
    def test_validation_and_approval_share_snapshot(self):
        host = ExecutionHost.__new__(ExecutionHost)
        host._lock = threading.Lock()
        host._closed = False
        host._authorization = Mock()
        host._principal = object()
        plan = {"tasks": [{"request": {"task": "original"}}]}

        def validate(snapshot):
            self.assertIsNot(snapshot, plan)
            plan["tasks"][0]["request"]["task"] = "changed"

        with patch("execution_host.layers", side_effect=validate):
            host.approve(plan)
        args = host._authorization.approve.call_args.args
        self.assertEqual(args[1]["tasks"][0]["request"]["task"], "original")
        self.assertEqual(args[2], ["original"])
