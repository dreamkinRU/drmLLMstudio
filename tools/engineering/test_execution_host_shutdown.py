import threading
import unittest
from mcp_bridge import Session

class ShutdownTests(unittest.TestCase):
    def test_closed_session_never_executes(self):
        session = Session(execute=lambda *_: self.fail("executed after close"))
        session.close()
        _, cancelled = session.run_approved(1, {})
        self.assertTrue(cancelled)

    def test_active_execution_cancelled(self):
        started = threading.Event()
        results = []
        def execute(plan, cancel):
            started.set()
            return cancel.wait(2)
        session = Session(execute=execute)
        thread = threading.Thread(target=lambda: results.append(session.run_approved(1, {})))
        thread.start()
        try:
            self.assertTrue(started.wait(2))
        finally:
            session.close()
            thread.join(3)
        self.assertFalse(thread.is_alive())
        self.assertEqual(results, [(True, True)])

    def test_pre_cancelled_execution_never_starts(self):
        session = Session(execute=lambda *_: self.fail("executed after cancellation"))
        event = threading.Event()
        event.set()
        _, cancelled = session.run_approved(1, {}, event)
        self.assertTrue(cancelled)
        self.assertEqual(session._active, {})

    def test_request_id_reusable_after_cancellation(self):
        session = Session(execute=lambda plan, cancel: 42)
        event = threading.Event()
        event.set()
        self.assertTrue(session.run_approved(1, {}, event)[1])
        self.assertEqual(session.run_approved(1, {}), (42, False))

    def test_host_cancel_before_worker_dispatch(self):
        from execution_host import ExecutionHost
        from concurrent.futures import ThreadPoolExecutor
        from unittest.mock import Mock
        host = ExecutionHost.__new__(ExecutionHost)
        host._lock = threading.Lock()
        host._pool = ThreadPoolExecutor(max_workers=1)
        host._pending = host._pending_id = host._cancel = None
        host._closed = False
        host._session = Mock()
        gate = threading.Event()
        host._pool.submit(gate.wait, 5)
        host._session.dispatch.side_effect = lambda message, cancel=None: (
            cancel.is_set() if cancel is not None else None)
        try:
            for invalid in ({"jsonrpc":"invalid","id":7}, {"jsonrpc":"2.0","id":True}, {"jsonrpc":"2.0"}):
                host.dispatch(dict(invalid, method="tools/call", params={"name":"execute_plan"}))
                self.assertIsNone(host._pending)
            future = host.dispatch({"jsonrpc":"2.0","id":7,"method":"tools/call",
                                    "params":{"name":"execute_plan"}})
            host.dispatch({"jsonrpc":"invalid","method":"notifications/cancelled",
                           "params":{"requestId":7}})
            self.assertFalse(host._cancel.is_set())
            host.dispatch({"jsonrpc":"2.0","method":"notifications/cancelled",
                           "params":{"requestId":7}})
            gate.set()
            self.assertTrue(future.result(timeout=5))
        finally:
            gate.set()
            host.close()
