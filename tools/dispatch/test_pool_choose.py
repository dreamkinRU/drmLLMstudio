"""B073/D1-33: the CAS pool delegates selection to the approved D1-01 choose."""
from copy import deepcopy
import unittest

from pool import blank, select, transition, validate


def fixture():
    cards = [
        {"id": "D1-31", "profile": "Python / Regression", "goal": "g", "tests": ["t"], "accept": "a",
         "files": ["tools/engineering/desktop_ownership.py"]},
        {"id": "D1-32", "profile": "Python / Regression", "goal": "g", "tests": ["t"], "accept": "a",
         "files": ["tools/engineering/test_skin_boundary_independent.py"]},
        {"id": "D3-31", "profile": "Visual + React", "goal": "g", "tests": ["t"], "accept": "a",
         "files": ["apps/desktop/tests/skin-profile-restore.test.mjs"]},
    ]
    plan = {"wave": "development-w1", "cards": cards, "base": "f" * 40}
    state = {"wave": "development-w1", "slots": {c["id"]: blank() for c in cards}}
    return plan, state


class TestPoolChoose(unittest.TestCase):
    def setUp(self):
        self.plan, self.state = fixture()

    def test_profile_is_advisory_not_a_filter(self):
        self.assertEqual(select(self.plan, self.state, "vibe-aaa-000000000001", "No such profile"), "D1-31")
        self.assertEqual(select(self.plan, self.state, "vibe-aaa-000000000001", "Visual + React"), "D3-31")
        self.assertEqual(select(self.plan, self.state, "vibe-aaa-000000000001"), "D1-31")

    def test_existing_own_claim_wins_over_new_open(self):
        self.state["slots"]["D3-31"].update(status="CLAIMED", session="vibe-aaa-000000000001")
        self.assertEqual(select(self.plan, self.state, "vibe-aaa-000000000001", "Python / Regression"), "D3-31")

    def test_foreign_claimed_is_never_selected_or_touched(self):
        self.state["slots"]["D1-31"].update(status="CLAIMED", session="vibe-bbb-000000000002")
        before = deepcopy(self.state)
        self.assertEqual(select(self.plan, self.state, "vibe-aaa-000000000001", "Python / Regression"), "D1-32")
        self.assertEqual(self.state, before)

    def test_session_holding_review_cannot_claim_again(self):
        self.state["slots"]["D1-31"].update(status="REVIEW", session="vibe-aaa-000000000001",
                                           commit="a" * 40, report="r")
        self.assertIsNone(select(self.plan, self.state, "vibe-aaa-000000000001", "Python / Regression"))

    def test_full_queue_returns_none(self):
        for i, slot in enumerate(self.state["slots"].values()):
            slot.update(status="CLAIMED", session=f"vibe-bbb-{i:012d}")
        self.assertIsNone(select(self.plan, self.state, "vibe-aaa-000000000001"))

    def test_claim_transition_uses_selector_and_stays_cas(self):
        key, new = transition(self.plan, self.state, "vibe-aaa-000000000001", "claim", profile="Visual + React")
        self.assertEqual(key, "D3-31")
        self.assertEqual(new["slots"]["D3-31"], {"status": "CLAIMED", "session": "vibe-aaa-000000000001",
                                                  "commit": "", "report": ""})
        self.assertEqual(self.state, fixture()[1])
        validate(self.plan, new)
        key2, new2 = transition(self.plan, new, "vibe-aaa-000000000001", "claim")
        self.assertEqual((key2, new2), (key, new))
        with self.assertRaises(ValueError):
            transition(self.plan, new, "vibe-aaa-000000000001", "review", key="D1-31", report="x")
        key3, new3 = transition(self.plan, new, "vibe-aaa-000000000001", "review", key=key,
                                commit="b" * 40, report="done")
        self.assertEqual(new3["slots"][key]["status"], "REVIEW")
        validate(self.plan, new3)

    def test_no_io_and_no_mutation_in_select(self):
        before = deepcopy((self.plan, self.state))
        select(self.plan, self.state, "vibe-aaa-000000000001", "Python / Regression")
        self.assertEqual((self.plan, self.state), before)


if __name__ == "__main__":
    unittest.main()
