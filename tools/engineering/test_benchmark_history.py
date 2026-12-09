import unittest
from benchmark_history import aggregate

class HistoryTests(unittest.TestCase):
    def test_stats(self):
        a=dict(schema=1,kind="sequential-cold-warm",commit="abc",run_id=1,attempt=1,baseline_seconds=20,optimized_seconds=5)
        b=dict(a,run_id=2,baseline_seconds=40)
        r=aggregate([a,b])
        self.assertEqual(r["baseline_seconds"],{"p50":30,"p95":40})
        self.assertEqual(r["paired_speedup"]["p50"],6)
        with self.assertRaises(ValueError):
            aggregate([a,a])
        with self.assertRaises(ValueError):
            aggregate([a,dict(b,commit="def")])
