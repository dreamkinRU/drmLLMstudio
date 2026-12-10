import unittest
from telemetry_summary import summarize
from test_telemetry_contract import record

class TimingTests(unittest.TestCase):
    def test_nested_time_separated(self):
        a,b=record(),record()
        b.update(span_id="child",parent_span_id=a["span_id"],duration_ms=30)
        row=summarize([a,b])[0]
        self.assertEqual(row["span_ms"],130)
        self.assertEqual(row["root_span_ms"],100)
        self.assertEqual(row["nested_spans"],1)
