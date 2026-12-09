import unittest
from testing_report import normalize

class TimingOriginTests(unittest.TestCase):
    def test_queue_and_rerun(self):
        run={"id":1,"head_sha":"abc","created_at":"2026-01-01T00:00:00Z","run_started_at":"2026-01-01T00:01:00Z"}
        jobs=[{"id":1,"name":"test","completed_at":"2026-01-01T00:03:00Z"}]
        report=normalize(run,jobs,"linux","baseline","test")
        self.assertEqual((report["queue_seconds"],report["wall_seconds"],report["elapsed_seconds"]),(60,120,180))
        report=normalize(dict(run,run_attempt=2),jobs,"linux","baseline","test")
        self.assertIsNone(report["queue_seconds"])
        self.assertIsNone(report["elapsed_seconds"])
