"""B074/D1-34: one-delta CAS guard on top of the approved D1-02 validator."""
import copy
import unittest

from queue_guard import blob_sha, guard

SESSION = "vibe-aaa-000000000001"
OTHER = "vibe-bbb-000000000002"
SHA = "a" * 40


def state():
    return {"wave": "development-w1", "slots": {
        "D1-31": {"status": "OPEN", "session": "", "commit": "", "report": ""},
        "D1-32": {"status": "OPEN", "session": "", "commit": "", "report": ""},
    }}


def claimed():
    s = state()
    s["slots"]["D1-31"] = {"status": "CLAIMED", "session": SESSION, "commit": "", "report": ""}
    return s


class TestQueueGuard(unittest.TestCase):
    def test_blob_sha_matches_git_formula(self):
        s = state()
        import hashlib, json
        raw = json.dumps(s, ensure_ascii=False, indent=2).encode() + b"\n"
        self.assertEqual(blob_sha(s), hashlib.sha1(b"blob %d\0" % len(raw) + raw).hexdigest())
        self.assertEqual(len(blob_sha(s)), 40)

    def test_open_to_claimed(self):
        before, after = state(), claimed()
        self.assertEqual(guard(blob_sha(before), before, after), "D1-31")

    def test_claimed_to_review_and_blocked(self):
        before = claimed()
        for status in ("REVIEW", "BLOCKED"):
            with self.subTest(status=status):
                after = copy.deepcopy(before)
                after["slots"]["D1-31"].update(status=status, commit=SHA if status == "REVIEW" else "",
                                               report="evidence")
                self.assertEqual(guard(blob_sha(before), before, after), "D1-31")

    def test_worker_done_is_rejected(self):
        before = claimed()
        after = copy.deepcopy(before)
        after["slots"]["D1-31"].update(status="DONE", commit=SHA, report="x")
        with self.assertRaises(ValueError):
            guard(blob_sha(before), before, after)

    def test_stale_owner_is_rejected(self):
        before = claimed()
        after = copy.deepcopy(before)
        after["slots"]["D1-31"].update(status="REVIEW", session=OTHER, commit=SHA, report="x")
        with self.assertRaises(ValueError):
            guard(blob_sha(before), before, after)

    def test_repeated_event_is_rejected(self):
        before = claimed()
        with self.assertRaises(ValueError):
            guard(blob_sha(before), before, copy.deepcopy(before))

    def test_second_slot_change_is_rejected(self):
        before, after = state(), claimed()
        after["slots"]["D1-32"].update(status="CLAIMED", session=OTHER)
        with self.assertRaises(ValueError):
            guard(blob_sha(before), before, after)

    def test_wrong_expected_sha_is_rejected(self):
        before, after = state(), claimed()
        with self.assertRaises(ValueError):
            guard("0" * 40, before, after)

    def test_force_is_rejected(self):
        before, after = state(), claimed()
        with self.assertRaises(ValueError):
            guard(blob_sha(before), before, after, force=True)

    def test_inputs_not_mutated(self):
        before, after = state(), claimed()
        snapshot = copy.deepcopy((before, after))
        guard(blob_sha(before), before, after)
        self.assertEqual((before, after), snapshot)


if __name__ == "__main__":
    unittest.main()
