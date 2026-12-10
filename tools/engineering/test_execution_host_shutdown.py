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
