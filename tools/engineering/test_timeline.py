import unittest
from timeline import timeline

class TimelineTests(unittest.TestCase):
    def test_overlap(self):
        origin="2026-01-01T00:00:00Z"
        job=dict(id="1",name="a",started_at="2026-01-01T00:00:02Z",seconds=10,steps=[])
        report=dict(started_at=origin,run_id=1,commit="abc",attempt=1,wall_seconds=12,jobs=[job,dict(job,id="2")])
        self.assertEqual([j["offset_seconds"] for j in timeline(report)["jobs"]],[2,2])
        report["jobs"][0]["started_at"]=None
        self.assertIsNone(timeline(report)["jobs"][0]["offset_seconds"])
        report["started_at"]=None
        with self.assertRaises(ValueError):
            timeline(report)
