import unittest
from telemetry_summary import summarize
from test_telemetry_contract import record

class AncestryTests(unittest.TestCase):
    def test_cycle(self):
        a,b=record(),record()
        a.update(span_id="a",parent_span_id="b")
        b.update(span_id="b",parent_span_id="a")
        with self.assertRaisesRegex(ValueError,"cyclic"):
            summarize([a,b])
    def test_partial_trace(self):
        a=record()
        a["parent_span_id"]="missing"
        self.assertEqual(summarize([a])[0]["spans"],1)
    def test_valid_chain(self):
        a,b=record(),record()
        b.update(span_id="child",parent_span_id=a["span_id"])
        self.assertEqual(summarize([a,b])[0]["spans"],2)
