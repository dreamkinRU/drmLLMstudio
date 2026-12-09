import unittest
from stage_comparison import stages

class StageTests(unittest.TestCase):
    def test_pairs(self):
        job = dict(name="test", seconds=10, conclusion="success", steps=[])
        a = dict(schema=1, source="github", commit="abc", environment="win",
                 workload="test", mode="baseline", conclusion="success",
                 wall_seconds=10, jobs=[job])
        b = dict(a, mode="optimized", wall_seconds=5,
                 jobs=[dict(job, seconds=5), dict(job, name="extra")])
        rows = stages(a,b)["jobs"]
        self.assertIsNone(rows[0]["speedup"])
        self.assertEqual(rows[1]["speedup"],2)
        with self.assertRaises(ValueError):
            stages(a,dict(b,jobs=[job,job]))
