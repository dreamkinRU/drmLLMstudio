"""D1-37: CAS retry never overwrites foreign state; lost response is recovered."""
import copy
import threading
import unittest

from claim_retry import Conflict, claim_with_retry

SESSION = "vibe-aaa-000000000001"


def state():
    return {"wave": "development-w1", "slots": {
        "D1-31": {"status": "OPEN", "session": "", "commit": "", "report": ""},
        "D1-32": {"status": "OPEN", "session": "", "commit": "", "report": ""},
    }}


class MockCAS:
    def __init__(self, initial):
        self.sha = "0" * 40
        self.state = copy.deepcopy(initial)
        self.writes = []
        self.lock = threading.Lock()

    def read(self):
        with self.lock:
            return self.sha, copy.deepcopy(self.state)

    def write(self, expected_sha, new_state):
        with self.lock:
            self.writes.append((expected_sha, copy.deepcopy(new_state)))
            if expected_sha != self.sha:
                raise Conflict("stale")
            self.sha = "f" * 40
            self.state = copy.deepcopy(new_state)
            return self.sha


class TestClaimRetry(unittest.TestCase):
    def test_first_attempt_success(self):
        cas = MockCAS(state())
        key, st = claim_with_retry(cas.read, cas.write, SESSION)
        self.assertEqual(key, "D1-31")
        self.assertEqual(st["slots"]["D1-31"]["session"], SESSION)

    def test_conflict_retries_with_reload_and_never_touches_foreign(self):
        cas = MockCAS(state())
        original_write = cas.write
        calls = {"n": 0}
        def flaky(expected_sha, new_state):
            calls["n"] += 1
            if calls["n"] == 1:
                # foreign writer moves the head first
                original_write("0" * 40, {**copy.deepcopy(cas.state), "slots": {
                    **cas.state["slots"],
                    "D1-31": {"status": "CLAIMED", "session": "vibe-bbb-000000000002",
                              "commit": "", "report": ""}}})
                raise Conflict("stale")
            return original_write(expected_sha, new_state)
        key, st = claim_with_retry(cas.read, flaky, SESSION)
        self.assertEqual(key, "D1-32")
        self.assertEqual(st["slots"]["D1-31"]["session"], "vibe-bbb-000000000002")
        for expected_sha, new in cas.writes[1:]:
            self.assertNotEqual(new["slots"]["D1-31"]["session"], SESSION)

    def test_lost_response_finds_own_claimed(self):
        cas = MockCAS(state())
        def lost(expected_sha, new_state):
            cas.write(expected_sha, new_state)
            raise TimeoutError("lost")
        key, st = claim_with_retry(cas.read, lost, SESSION)
        self.assertEqual(key, "D1-31")
        self.assertEqual(st["slots"]["D1-31"]["status"], "CLAIMED")

    def test_attempt_limit_reports(self):
        cas = MockCAS(state())
        def always_conflict(expected_sha, new_state):
            raise Conflict("stale")
        with self.assertRaises(RuntimeError):
            claim_with_retry(cas.read, always_conflict, SESSION, max_attempts=3)

    def test_guard_rejects_foreign_delta(self):
        cas = MockCAS(state())
        def guard(expected_sha, before, after):
            changed = [k for k in before["slots"] if before["slots"][k] != after["slots"][k]]
            if len(changed) != 1 or after["slots"][changed[0]]["session"] != SESSION:
                raise ValueError("foreign delta")
        key, _ = claim_with_retry(cas.read, cas.write, SESSION, guard=guard)
        self.assertEqual(key, "D1-31")

    def test_three_parallel_writers_one_slot_each(self):
        cas = MockCAS({"wave": "w", "slots": {f"D1-3{i}": {"status": "OPEN", "session": "",
                                                           "commit": "", "report": ""} for i in (1, 2, 3)}})
        results, errors = [], []
        def worker(i):
            try:
                key, _ = claim_with_retry(cas.read, cas.write, f"vibe-w{i:02d}-00000000000{i}", max_attempts=20)
                results.append(key)
            except RuntimeError:
                errors.append(i)
        threads = [threading.Thread(target=worker, args=(i,)) for i in range(3)]
        for t in threads: t.start()
        for t in threads: t.join()
        final = cas.read()[1]
        owners = [v["session"] for v in final["slots"].values()]
        self.assertEqual(sorted(results), ["D1-31", "D1-32", "D1-33"])
        self.assertEqual(errors, [])
        self.assertEqual(len(set(owners)), 3)


if __name__ == "__main__":
    unittest.main()
