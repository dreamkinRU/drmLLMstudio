import threading
import unittest
from unittest.mock import Mock
from execution_host import ExecutionHost


class DispatchSnapshotTests(unittest.TestCase):
    def test_control_message_is_detached(self):
        host = ExecutionHost.__new__(ExecutionHost)
        host._lock = threading.Lock()
        host._closed = False
        host._session = Mock()
        message = {"jsonrpc": "2.0", "id": 1, "method": "ping",
                   "params": {"nested": {"value": 1}}}
        host.dispatch(message)
        sent = host._session.dispatch.call_args.args[0]
        message["params"]["nested"]["value"] = 2
        self.assertEqual(sent["params"]["nested"]["value"], 1)
