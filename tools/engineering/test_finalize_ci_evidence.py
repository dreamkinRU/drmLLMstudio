import unittest
from finalize_ci_evidence import accepted, snapshot, wait_for_final, readiness, wait_two_phase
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

    def test_two_phase_wait_and_adaptive_tail(self):
        now = [0]
        calls = []
        ids = list(REQUIRED_GATES)
        def listing(*args):
            calls.append(("list", now[0]))
            count = 0 if now[0] == 0 else len(ids)-1 if now[0] < 75 else len(ids)
            return [{"workflow_id": w, "id": w, "run_attempt": 1,
                     "status": "completed", "conclusion": "success"} for w in ids[:count]]
        result = {"route": "full", "gates": {"status": "PASS", "verified": len(ids)},
                  "cycle": {"status": "PASS", "seconds": 75}}
        def reader(*args):
            calls.append(("full", now[0]))
            return result
        def sleep(delay):
            now[0] += delay
        self.assertEqual(wait_two_phase("o/r", "a", "t", 100, 60,
                         listing, reader, lambda: now[0], sleep), result)
        self.assertEqual(calls, [("list", 0), ("list", 60), ("list", 75), ("full", 75)])

    def test_latest_attempt_and_timeout_fail_closed(self):
        w = next(iter(REQUIRED_GATES))
        runs = [{"workflow_id": w, "id": 1, "run_attempt": 1,
                 "status": "completed", "conclusion": "success"},
                {"workflow_id": w, "id": 1, "run_attempt": 2,
                 "status": "in_progress", "conclusion": None}]
        self.assertEqual(readiness(runs), 0)
        self.assertIsNone(wait_two_phase("o/r", "a", "t", 0, 60,
                          lambda *a: runs, lambda *a: None))

    def test_missing_gate_exits_after_grace(self):
        now = [0]
        runs = [{"workflow_id": w, "id": w, "run_attempt": 1,
                 "status": "completed", "conclusion": "success"} for w in list(REQUIRED_GATES)[:-1]]
        result = wait_two_phase("o/r", "a", "t", 3500, 60,
                                lambda *a: runs, lambda *a: None,
                                lambda: now[0], lambda d: now.__setitem__(0, now[0]+d))
        self.assertEqual(now[0], 120)
        self.assertFalse(accepted(result))
        self.assertEqual(result["early_exit"]["missing"], [list(REQUIRED_GATES.values())[-1]])

    def test_failed_gate_exits_immediately(self):
        w = next(iter(REQUIRED_GATES))
        runs = [{"workflow_id": w, "id": w, "run_attempt": 1,
                 "status": "completed", "conclusion": "failure"}]
        result = wait_two_phase("o/r", "a", "t", listing=lambda *a: runs,
                                reader=lambda *a: None, sleep=lambda d: self.fail("unexpected wait"))
        self.assertFalse(accepted(result))
        self.assertEqual(result["early_exit"]["failed"], [REQUIRED_GATES[w]])

    def test_lightweight_route_is_not_full_acceptance(self):
        result = {"route": "lightweight", "gates": {"status": "NOT_APPLICABLE", "verified": 0},
                  "cycle": {"status": "NOT_APPLICABLE", "seconds": None}}
        self.assertFalse(accepted(result))
