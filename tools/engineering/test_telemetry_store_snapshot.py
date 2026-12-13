import unittest
from unittest.mock import patch
from telemetry_store import Store
from telemetry_contract import validate
from test_telemetry_contract import record


class StoreSnapshotTests(unittest.TestCase):
    def test_detached_span(self):
        store = Store(":memory:")
        original = record()
        span = original["span_id"]
        def mutate(snapshot):
            validate(snapshot)
            original["span_id"] = "changed"
            original["tokens"]["input"] = -1
        try:
            with patch("telemetry_store.validate", side_effect=mutate):
                store.put(original)
            saved, = store.records()
            self.assertEqual(saved["span_id"], span)
            validate(saved)
        finally:
            store.close()
