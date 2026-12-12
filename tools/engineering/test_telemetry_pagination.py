import unittest
from telemetry_store import Store
from test_telemetry_contract import record


class PaginationTests(unittest.TestCase):
    def test_pages(self):
        s = Store(":memory:")
        try:
            for trace, span in [("b", "a"), ("a", "b"), ("a", "a")]:
                r = record()
                r.update(trace_id=trace, span_id=span)
                s.put(r)
            first = s.page(2)
            self.assertEqual(first, s.records()[:2])
            last = first[-1]
            second = s.page(2, (last["trace_id"], last["span_id"]))
            self.assertEqual(first + second, s.records())
            self.assertEqual(s.page(2, ("b", "a")), [])
            for limit in (True, 0, -1, 10001, 1.5):
                with self.assertRaises(ValueError):
                    s.page(limit)
            for cursor in ("ab", ("a",), ("a", 1)):
                with self.assertRaises(ValueError):
                    s.page(2, cursor)
        finally:
            s.close()
