import unittest
from stage_markdown import render

class MarkdownTests(unittest.TestCase):
    def test_missing_and_escape(self):
        row=dict(name="a|@<b>",baseline_seconds=5,optimized_seconds=None,speedup=None,steps=[])
        result=render({"jobs":[row]})
        self.assertIn("5.00s | — | —",result)
        self.assertNotIn("@",result)
        self.assertNotIn("<b>",result)
