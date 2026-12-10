import unittest
from telemetry_store import Store
from test_telemetry_contract import record


class BatchTests(unittest.TestCase):
    def setUp(self):
        self.store = Store(":memory:")
        self.addCleanup(self.store.close)

    def test_batch_deduplicates(self):
        a = record()
        b = dict(a, span_id="second")
        self.store.put_many([a, b, a])
        self.assertEqual(len(self.store.records()), 2)

    def test_conflict_rolls_back(self):
        a = record()
        self.store.put(a)
        with self.assertRaises(ValueError):
            self.store.put_many([dict(a, span_id="second"), dict(a, duration_ms=101)])
        self.assertEqual(self.store.records(), [a])

    def test_invalid_rolls_back(self):
        a = record()
        with self.assertRaises(ValueError):
            self.store.put_many([a, dict(a, attempt=False)])
        self.assertEqual(self.store.records(), [])

    def test_limit(self):
        with self.assertRaises(ValueError):
            self.store.put_many(record() for _ in range(1001))
        self.assertEqual(self.store.records(), [])

    def test_empty(self):
        self.store.put_many([])
        self.assertEqual(self.store.records(), [])

    def test_reused_generator_record(self):
        a = record()
        def rows():
            for span in ("one", "two"):
                a["span_id"] = span
                yield a
        self.store.put_many(rows())
        self.assertEqual([r["span_id"] for r in self.store.records()], ["one", "two"])

    def test_internal_conflict(self):
        a = record()
        with self.assertRaises(ValueError):
            self.store.put_many([a, dict(a, duration_ms=101)])
        self.assertEqual(self.store.records(), [])
