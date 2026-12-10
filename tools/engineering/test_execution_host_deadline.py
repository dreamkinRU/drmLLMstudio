import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import Mock
from execution_host import ExecutionHost

class DeadlineTests(unittest.TestCase):
    def test_noncooperative_worker(self):
        host=ExecutionHost.__new__(ExecutionHost)
        host._lock=threading.Lock()
        host._pool=ThreadPoolExecutor(max_workers=1)
        host._session=Mock()
        host._closed=False
        host._cancel=threading.Event()
        gate=threading.Event()
        started=threading.Event()
        def work():
            started.set()
            gate.wait(5)
        host._pending=host._pool.submit(work)
        try:
            self.assertTrue(started.wait(2))
            self.assertFalse(host.close(timeout=0))
            self.assertTrue(host._cancel.is_set())
            with self.assertRaises(RuntimeError):
                host.dispatch({})
        finally:
            gate.set()
            self.assertTrue(host.close(timeout=5))
        host._session.close.assert_called_once()

    def test_cancelled_pending_future_is_complete(self):
        from concurrent.futures import Future
        host=ExecutionHost.__new__(ExecutionHost)
        host._lock=threading.Lock()
        host._pool=Mock()
        host._session=Mock()
        host._closed=False
        host._cancel=threading.Event()
        host._pending=Future()
        host._pending.cancel()
        self.assertTrue(host.close(timeout=0))
        self.assertTrue(host._cancel.is_set())

    def test_invalid_shutdown_timeout(self):
        host=ExecutionHost.__new__(ExecutionHost)
        for value in (True, None, "1", -1, float("nan"), float("inf"), threading.TIMEOUT_MAX * 2, 10**1000):
            with self.subTest(value=value), self.assertRaises(ValueError):
                host.close(timeout=value)

    def test_worker_base_exception_is_completion(self):
        from concurrent.futures import Future
        host=ExecutionHost.__new__(ExecutionHost)
        host._lock=threading.Lock()
        host._pool=Mock()
        host._session=Mock()
        host._closed=False
        host._cancel=threading.Event()
        host._pending=Future()
        host._pending.set_exception(KeyboardInterrupt())
        self.assertTrue(host.close(timeout=0))

    def test_caller_interrupt_propagates(self):
        from concurrent.futures import Future
        from unittest.mock import patch
        host=ExecutionHost.__new__(ExecutionHost)
        host._lock=threading.Lock()
        host._pool=Mock()
        host._session=Mock()
        host._closed=False
        host._cancel=threading.Event()
        host._pending=Future()
        with patch("execution_host.wait", side_effect=KeyboardInterrupt):
            with self.assertRaises(KeyboardInterrupt):
                host.close(timeout=1)

    def test_session_close_failure_shuts_down_pool(self):
        host=ExecutionHost.__new__(ExecutionHost)
        host._lock=threading.Lock()
        host._pool=Mock()
        host._session=Mock()
        host._session.close.side_effect=RuntimeError("close failed")
        host._closed=False
        host._cancel=threading.Event()
        host._pending=None
        with self.assertRaises(RuntimeError):
            host.close(timeout=0)
        host._pool.shutdown.assert_called_once_with(wait=False, cancel_futures=True)
        self.assertTrue(host._cancel.is_set())
