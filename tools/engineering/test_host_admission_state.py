import threading
import unittest
from concurrent.futures import Future
from unittest.mock import Mock
from execution_host import ExecutionHost


class AdmissionStateTests(unittest.TestCase):
    def test_submit_failure_preserves_state(self):
        host = ExecutionHost.__new__(ExecutionHost)
        host._lock = threading.Lock()
        host._closed = False
        host._session = Mock()
        host._pool = Mock()
        host._pool.submit.side_effect = RuntimeError("submit failed")
        previous = Future()
        previous.set_result(None)
        cancel = threading.Event()
        host._pending = previous
        host._pending_id = 1
        host._cancel = cancel
        message = {"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                   "params": {"name": "execute_plan"}}
        with self.assertRaises(RuntimeError):
            host.dispatch(message)
        self.assertIs(host._pending, previous)
        self.assertEqual(host._pending_id, 1)
        self.assertIs(host._cancel, cancel)
