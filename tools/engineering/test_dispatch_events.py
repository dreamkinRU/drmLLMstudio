"""Worker queue transition regressions, without Git or network calls."""

from copy import deepcopy
import unittest

from dispatch_events import check


def blank():
    return dict(status="OPEN", session="", commit="", report="")


def snapshot():
    return dict(
        wave="w1-1",
        slots={
            "D1-01": blank(),
            "D1-02": dict(status="CLAIMED", session="session-0002", commit="", report=""),
            "D1-03": dict(status="DONE", session="session-0003", commit="a" * 40, report="accepted"),
        },
    )


class TestDispatchEvents(unittest.TestCase):
    def setUp(self):
        self.before = snapshot()
        self.after = deepcopy(self.before)

    def update(self, key="D1-02", **fields):
        self.after["slots"][key].update(fields)

    def rejected(self):
        with self.assertRaises(ValueError):
            check(self.before, self.after)

    def test_claim_unique(self):
        self.update("D1-01", status="CLAIMED", session="session-0001")
        self.assertEqual(check(self.before, self.after), "D1-01")

    def test_review_same_session_full_sha(self):
        self.update(status="REVIEW", commit="b" * 40, report="PASS 7 tests")
        self.assertEqual(check(self.before, self.after), "D1-02")

    def test_blocked_same_session_no_sha(self):
        self.update(status="BLOCKED", report="Windows unavailable")
        self.assertEqual(check(self.before, self.after), "D1-02")

    def test_no_mutations(self):
        self.update(status="REVIEW", commit="b" * 40, report="PASS")
        copies = deepcopy((self.before, self.after))
        check(self.before, self.after)
        self.assertEqual((self.before, self.after), copies)
        self.update(session="session-0009")
        copies = deepcopy((self.before, self.after))
        self.rejected()
        self.assertEqual((self.before, self.after), copies)

    def test_duplicate_session_even_from_done(self):
        self.update("D1-01", status="CLAIMED", session="session-0003")
        self.rejected()

    def test_review_or_blocked_owner_swap(self):
        for status, commit in (("REVIEW", "b" * 40), ("BLOCKED", "")):
            with self.subTest(status=status):
                self.update(status=status, commit=commit, report="result", session="session-0009")
                self.rejected()

    def test_invalid_result_shas(self):
        for sha in ("", "b" * 39, "b" * 41, "g" * 40, "B" * 40):
            with self.subTest(sha=sha):
                self.update(status="REVIEW", commit=sha, report="result")
                self.rejected()

    def test_report_required(self):
        for report in ("", "   ", "x" * 901):
            with self.subTest(report=report):
                self.update(status="REVIEW", commit="b" * 40, report=report)
                self.rejected()
                self.update(status="BLOCKED", commit="")
                self.rejected()

    def test_blocked_sha_rejected(self):
        self.update(status="BLOCKED", commit="b" * 40, report="failure")
        self.rejected()

    def test_open_claim_requires_blank_result(self):
        for fields in ({"commit": "b" * 40}, {"report": "premature"}):
            with self.subTest(fields=fields):
                self.after = deepcopy(self.before)
                self.update("D1-01", status="CLAIMED", session="session-0001", **fields)
                self.rejected()

    def test_forbidden_transitions(self):
        self.update(status="DONE", commit="b" * 40, report="self-approved")
        self.rejected()
        self.after = deepcopy(self.before)
        self.after["slots"]["D1-02"] = blank()
        self.rejected()
        self.after = deepcopy(self.before)
        self.update("D1-01", status="REVIEW", session="session-0001", commit="b" * 40, report="skipped claim")
        self.rejected()
        self.after = deepcopy(self.before)
        self.update("D1-03", report="modified completed record")
        self.rejected()

    def test_two_changes(self):
        self.update("D1-01", status="CLAIMED", session="session-0001")
        self.update(status="BLOCKED", report="failure")
        self.rejected()

    def test_lost_or_added_slot(self):
        del self.after["slots"]["D1-03"]
        self.rejected()
        self.after = deepcopy(self.before)
        self.after["slots"]["D1-04"] = blank()
        self.rejected()

    def test_wave_changed(self):
        self.update("D1-01", status="CLAIMED", session="session-0001")
        self.after["wave"] = "w2"
        self.rejected()

    def test_repeated_event(self):
        self.rejected()
        self.update("D1-01", status="CLAIMED", session="session-0001")
        self.assertEqual(check(self.before, self.after), "D1-01")
        with self.assertRaises(ValueError):
            check(self.after, deepcopy(self.after))

    def test_unchanged_invalid_slot_detected(self):
        self.before["slots"]["D1-03"]["session"] = "session-0002"
        self.after = deepcopy(self.before)
        self.update("D1-01", status="CLAIMED", session="session-0001")
        self.rejected()

    def test_claim_invalid_session(self):
        for session in ("", "short", "SESSION-0001", "x" * 49):
            with self.subTest(session=session):
                self.update("D1-01", status="CLAIMED", session=session)
                self.rejected()


if __name__ == "__main__":
    unittest.main()
