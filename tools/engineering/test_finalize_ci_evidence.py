import unittest
from finalize_ci_evidence import accepted, snapshot, wait_for_final
from ci_evidence import REQUIRED_GATES


class FinalEvidenceTests(unittest.TestCase):
    def test_unstable_discovery(self):
        calls = iter([[], [(1, 1)]])
        self.assertIsNone(snapshot("o/r", "a", "t", lambda *a: next(calls)))

    def test_complete_profile_and_elapsed_time(self):
        ids = [(i, 1) for i in REQUIRED_GATES]
        def collector(repo, run_id, attempt, token):
            start = "2026-01-01T00:00:00Z"
            end = "2026-01-01T00:02:00Z"
            return {"run": {"id": run_id, "run_attempt": attempt, "head_sha": "a",
                            "event": "pull_request", "workflow_id": run_id,
                            "status": "completed", "conclusion": "success",
                            "created_at": start, "run_started_at": start},
                    "jobs": [{"id": run_id, "started_at": start, "completed_at": end,
                              "conclusion": "success"}]}
        result = snapshot("o/r", "a", "t", lambda *a: ids, collector)
        self.assertTrue(accepted(result))
        self.assertEqual(result["cycle"]["seconds"], 120)
        self.assertFalse(accepted(snapshot("o/r", "a", "t", lambda *a: ids[:-1], collector)))

    def test_timeout_and_retry(self):
        now = [0]
        def sleep(seconds):
            now[0] += seconds
        calls = []
        def reader(*args):
            calls.append(args)
            return None
        self.assertIsNone(wait_for_final("o/r", "a", "t", 5, 3, reader, lambda: now[0], sleep))
        self.assertEqual(now[0], 5)
        self.assertEqual(len(calls), 3)
