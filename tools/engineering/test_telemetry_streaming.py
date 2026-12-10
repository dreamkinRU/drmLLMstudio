import unittest
from telemetry_summary import summarize
from test_telemetry_contract import record


class StreamingTests(unittest.TestCase):
    def test_reused_record(self):
        def rows():
            r = record()
            r.update(span_id="child", parent_span_id="root")
            yield r
            r.update(span_id="root", parent_span_id=None)
            yield r
        group, = summarize(rows())
        self.assertEqual(group["spans"], 2)
        self.assertEqual(group["nested_spans"], 1)
        self.assertEqual(group["known_tokens"], 300)

    def test_forward_cycle(self):
        def rows():
            for span, parent in [("a", "b"), ("b", "a")]:
                r = record()
                r.update(span_id=span, parent_span_id=parent)
                yield r
        with self.assertRaisesRegex(ValueError, "cyclic"):
            summarize(rows())
