"""D1-35: Auto Next proposes the next OPEN globally, without side effects."""
import copy
import unittest

from auto_next import next_open

SESSION = "vibe-aaa-000000000001"
OTHER = "vibe-bbb-000000000002"


def source(sid, priority, stage="ACTIVE", cards=("D1-31",), slots=None):
    plan = {"wave": sid, "base": "f" * 40,
            "cards": [{"id": c, "profile": "Python"} for c in cards]}
    state = {"wave": sid, "slots": slots if slots is not None else
             {c: {"status": "OPEN", "session": "", "commit": "", "report": ""} for c in cards}}
    return {"id": sid, "type": "cas", "stage": stage, "priority": priority,
            "plan": plan, "state": state}


def claimed(slots, key, who):
    s = copy.deepcopy(slots)
    s[key] = {"status": "CLAIMED", "session": who, "commit": "", "report": ""}
    return s


class TestAutoNext(unittest.TestCase):
    def test_priority_order_across_active_sources(self):
        low = source("dev", 0, cards=("D1-31",))
        high = source("acc", -10, cards=("D2-17",))
        proposal, unknown = next_open([low, high], SESSION)
        self.assertEqual((proposal["source"], proposal["task"]), ("acc", "D2-17"))
        self.assertEqual(unknown, [])

    def test_gated_and_review_only_ignored(self):
        gated = source("reserve", 30, stage="GATED")
        review = source("w1-1", 10, stage="REVIEW_ONLY")
        dev = source("dev", 0)
        proposal, _ = next_open([gated, review, dev], SESSION)
        self.assertEqual(proposal["source"], "dev")

    def test_foreign_claimed_skipped(self):
        s = source("dev", 0, cards=("D1-31", "D1-32"),
                   slots=claimed({"D1-31": {"status": "OPEN", "session": "", "commit": "", "report": ""},
                                  "D1-32": {"status": "OPEN", "session": "", "commit": "", "report": ""}},
                                 "D1-31", OTHER))
        proposal, _ = next_open([s], SESSION)
        self.assertEqual(proposal["task"], "D1-32")

    def test_own_claimed_has_priority(self):
        slots = claimed({"D1-31": {"status": "OPEN", "session": "", "commit": "", "report": ""},
                         "D1-32": {"status": "OPEN", "session": "", "commit": "", "report": ""}},
                        "D1-32", SESSION)
        s = source("dev", 0, cards=("D1-31", "D1-32"), slots=slots)
        proposal, _ = next_open([s], SESSION)
        self.assertEqual(proposal["task"], "D1-32")

    def test_after_review_proposes_next_open(self):
        slots = {"D1-31": {"status": "REVIEW", "session": SESSION, "commit": "a" * 40, "report": "r"},
                 "D1-32": {"status": "OPEN", "session": "", "commit": "", "report": ""}}
        s = source("dev", 0, cards=("D1-31", "D1-32"), slots=slots)
        proposal, _ = next_open([s], SESSION)
        self.assertEqual(proposal["task"], "D1-32")

    def test_unreadable_source_is_unknown_not_empty(self):
        broken = {"id": "acc", "type": "cas", "stage": "ACTIVE", "priority": -10,
                  "plan": None, "state": None}
        dev = source("dev", 0)
        proposal, unknown = next_open([broken, dev], SESSION)
        self.assertEqual(proposal["source"], "dev")
        self.assertEqual(unknown, ["acc"])

    def test_zero_candidates(self):
        s = source("dev", 0, slots={"D1-31": {"status": "CLAIMED", "session": OTHER,
                                              "commit": "", "report": ""}})
        self.assertEqual(next_open([s], SESSION), (None, []))

    def test_invalid_session_rejected(self):
        with self.assertRaises(ValueError):
            next_open([source("dev", 0)], "")

    def test_no_mutation(self):
        s = source("dev", 0)
        snapshot = copy.deepcopy(s)
        next_open([s], SESSION)
        self.assertEqual(s, snapshot)


if __name__ == "__main__":
    unittest.main()
