import unittest
from telemetry_summary import summarize
from test_telemetry_contract import record

class SummaryTests(unittest.TestCase):
    def test_summary(self):
        a=record()
        b=record()
        b["span_id"]="other"
        b["tokens"]=dict(input=None,output=None,cached_input=None,reasoning=None,source="unavailable")
        rows=summarize([a,b])
        self.assertEqual(rows[0]["known_tokens"],150)
        self.assertEqual(rows[1]["unknown_spans"],1)
    def test_duplicate(self):
        with self.assertRaises(ValueError):
            summarize([record(),record()])
