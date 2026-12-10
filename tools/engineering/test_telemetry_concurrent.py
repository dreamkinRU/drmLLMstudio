import unittest
from concurrent.futures import ThreadPoolExecutor
from telemetry_store import Store
from test_telemetry_contract import record

class ConcurrentStoreTests(unittest.TestCase):
    def test_shared_store(self):
        store = Store(":memory:")
        def write(i):
            r = record()
            r["span_id"] = str(i % 20)
            store.put(r)
            store.records()
        try:
            with ThreadPoolExecutor(max_workers=8) as pool:
                list(pool.map(write, range(100)))
            self.assertEqual(len(store.records()), 20)
        finally:
            store.close()
