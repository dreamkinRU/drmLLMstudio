import unittest
from telemetry_store import Store
from telemetry_meter import measure
from test_telemetry_contract import record

class StoreTests(unittest.TestCase):
    def test_dedup(self):
        s=Store(":memory:")
        try:
            r=record()
            s.put(r)
            s.put(r)
            self.assertEqual(len(s.records()),1)
            r["duration_ms"]+=1
            with self.assertRaises(ValueError):
                s.put(r)
        finally:
            s.close()
    def test_measure(self):
        r=record()
        self.assertEqual(measure(r,lambda:42),42)
        self.assertEqual(r["status"],"success")
        self.assertGreaterEqual(r["duration_ms"],0)
    def test_failure(self):
        r=record()
        with self.assertRaises(ZeroDivisionError):
            measure(r,lambda:1/0)
        self.assertEqual(r["status"],"failure")

    def test_cancelled(self):
        from concurrent.futures import CancelledError
        r=record()
        def cancel():
            raise CancelledError()
        with self.assertRaises(CancelledError):
            measure(r,cancel)
        self.assertEqual(r['status'],'cancelled')
        self.assertGreaterEqual(r['duration_ms'],0)

    def test_async_cancelled(self):
        from asyncio import CancelledError
        r = record()
        def cancel():
            raise CancelledError()
        with self.assertRaises(CancelledError):
            measure(r, cancel)
        self.assertEqual(r["status"], "cancelled")
        self.assertGreaterEqual(r["duration_ms"], 0)
