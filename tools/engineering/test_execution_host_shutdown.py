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
