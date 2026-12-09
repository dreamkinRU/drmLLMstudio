import unittest
from github_timing import collect

class ImportTests(unittest.TestCase):
    def test_pagination(self):
        calls = []
        def reader(path, token):
            calls.append(path)
            if "/jobs?" not in path:
                return {"id": 9, "run_attempt": 2, "head_sha": "abc", "status": "completed", "conclusion": "success", "created_at": "2026-01-01T00:00:00Z"}
            return {"total_count": 2, "jobs": [{"id": len(calls), "name": "test", "started_at": "2026-01-01T00:00:01Z", "completed_at": "2026-01-01T00:00:03Z"}]}
        result = collect("owner/repo",9,2,"fake","windows","baseline","full",reader)
        self.assertEqual(len(result["jobs"]),2)
        self.assertEqual(result["attempt"],2)
        self.assertTrue(all("/attempts/2" in p for p in calls))
    def test_unfinished(self):
        with self.assertRaises(ValueError):
            collect("owner/repo",9,1,"fake","windows","baseline","full",lambda p,t: {"status":"in_progress"})
