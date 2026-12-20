"""Unit tests for task selection against W1.1's manifest/state schema."""
from copy import deepcopy
import unittest

from dispatch_next import choose


def fixture():
    cards = [
        {"id": "D3-05", "profile": "Visual + React"},
        {"id": "D1-02", "profile": "Python"},
        {"id": "D1-01", "profile": "Python"},
        {"id": "D2-08", "profile": "Playwright"},
    ]
    plan = {"wave": "w1-1", "cards": cards, "base": "1" * 40}
    state = {"wave": "w1-1", "slots": {
        card["id"]: {"status": "OPEN", "session": "", "commit": "", "report": ""}
        for card in reversed(cards)
    }}
    return plan, state


def assign(state, key, session, status="CLAIMED"):
    state["slots"][key].update(
        status=status, session=session,
        commit="2" * 40 if status in {"REVIEW", "DONE"} else "",
        report="evidence" if status != "CLAIMED" else "",
    )


class TestChoose(unittest.TestCase):
    def setUp(self):
        self.plan, self.state = fixture()

    def choose(self, profile="Python", session="session-0001"):
        return choose(self.plan, self.state, session, profile)

    def test_exact_profile_and_manifest_order(self):
        self.assertEqual(self.choose(), "D1-02")
        self.assertEqual(self.choose("Visual + React"), "D3-05")
        self.assertIsNone(self.choose("python"))
        self.assertIsNone(self.choose("Visual"))
        self.assertIsNone(self.choose("Python "))

    def test_skip_busy_and_exhausted(self):
        assign(self.state, "D1-02", "session-0002")
        self.assertEqual(self.choose(), "D1-01")
        assign(self.state, "D1-01", "session-0003", "REVIEW")
        self.assertIsNone(self.choose())

    def test_existing_claim_has_priority_even_if_profile_changed(self):
        assign(self.state, "D2-08", "session-0001")
        self.assertEqual(self.choose(), "D2-08")

    def test_terminal_or_review_session_cannot_claim_again(self):
        for status in ("REVIEW", "BLOCKED", "DONE"):
            with self.subTest(status=status):
                assign(self.state, "D2-08", "session-0001", status)
                self.assertIsNone(self.choose())

    def test_wave_mismatch(self):
        self.state["wave"] = "w2"
        with self.assertRaises(ValueError):
            self.choose()

    def test_duplicate_card_id(self):
        self.plan["cards"].append(deepcopy(self.plan["cards"][0]))
        with self.assertRaises(ValueError):
            self.choose()

    def test_duplicate_session_even_if_not_caller(self):
        assign(self.state, "D3-05", "session-0002")
        assign(self.state, "D2-08", "session-0002", "DONE")
        with self.assertRaises(ValueError):
            self.choose()

    def test_missing_slot_even_after_candidate(self):
        del self.state["slots"]["D2-08"]
        with self.assertRaises(ValueError):
            self.choose()

    def test_unexpected_slot(self):
        self.state["slots"]["D1-99"] = deepcopy(self.state["slots"]["D1-01"])
        with self.assertRaises(ValueError):
            self.choose()

    def test_invalid_status_and_owner(self):
        for status, owner in (("INVALID", ""), ("OPEN", "session-0002"), ("CLAIMED", "")):
            with self.subTest(status=status, owner=owner):
                self.state["slots"]["D2-08"].update(status=status, session=owner)
                with self.assertRaises(ValueError):
                    self.choose()

    def test_no_mutations_in_success_and_error(self):
        for broken in (False, True):
            with self.subTest(broken=broken):
                if broken:
                    del self.state["slots"]["D2-08"]
                before = deepcopy((self.plan, self.state))
                if broken:
                    with self.assertRaises(ValueError):
                        self.choose()
                else:
                    self.assertEqual(self.choose(), "D1-02")
                self.assertEqual((self.plan, self.state), before)

    def test_invalid_input(self):
        for session, profile in (("", "Python"), ("session-0001", "")):
            with self.subTest(session=session, profile=profile):
                with self.assertRaises(ValueError):
                    choose(self.plan, self.state, session, profile)


if __name__ == "__main__":
    unittest.main()
