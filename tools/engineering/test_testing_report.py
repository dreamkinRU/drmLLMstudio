import unittest
from testing_report import normalize, compare, markdown

class ReportTests(unittest.TestCase):
    def test_pair(self):
        run = {"id": 1, "head_sha": "abc", "created_at": "2026-01-01T00:00:00Z", "conclusion": "success"}
        job = {"id": 2, "name": "test", "started_at": "2026-01-01T00:00:01Z", "completed_at": "2026-01-01T00:00:10Z"}
        a = normalize(run, [job, {**job, "id": 3}], "windows", "baseline", "full")
        b = normalize({**run, "id": 4}, [{**job, "completed_at": "2026-01-01T00:00:05Z"}], "windows", "optimized", "full")
        self.assertEqual(a["wall_seconds"], 10)
        self.assertEqual(compare(a,b)["speedup"], 2)
        self.assertIn("2.00x", markdown(compare(a,b)))
        with self.assertRaises(ValueError):
            compare(a, {**b, "commit": "different"})
        with self.assertRaises(ValueError):
            compare(a, {**b, "conclusion": "failure"})
