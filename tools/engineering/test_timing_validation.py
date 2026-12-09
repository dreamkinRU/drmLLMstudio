import unittest
from testing_report import duration, compare

class TimingValidationTests(unittest.TestCase):
    def test_bad_timestamps(self):
        for value in ("bad", "2026-01-01T00:00:00", None, 123):
            self.assertIsNone(duration(value, "2026-01-01T00:00:01Z"))

    def test_invalid_wall(self):
        a=dict(schema=1,source="github",commit="abc",environment="win",
               workload="test",mode="baseline",conclusion="success",wall_seconds=10)
        for value in (float("nan"),float("inf"),True,"10",0,-1,None):
            with self.assertRaises(ValueError):
                compare(a,dict(a,mode="optimized",wall_seconds=value))
        self.assertEqual(compare(a,dict(a,mode="optimized",wall_seconds=5))["speedup"],2)
