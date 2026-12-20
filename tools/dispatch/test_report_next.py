"""D1-38: only a confirmed REVIEW/BLOCKED unlocks the next-OPEN proposal."""
import copy
import unittest

from report_next import after_report

SESSION = "vibe-aaa-000000000001"
OTHER = "vibe-bbb-000000000002"


def source(sid, priority, slots, cards=("D1-31", "D1-32")):
    plan = {"wave": sid, "base": "b" * 40,
            "cards": [{"id": c, "profile": "Python"} for c in cards]}
    return {"id": sid, "type": "cas", "stage": "ACTIVE", "priority": priority,
            "plan": plan, "state": {"wave": sid, "slots": slots}}


def blank():
    return {"status": "OPEN", "session": "", "commit": "", "report": ""}


def registry(*sources):
    return {"schema": 1, "sources": list(sources)}


def load_factory(mapping):
    return lambda s: (mapping[s["id"]]["plan"], mapping[s["id"]]["state"])


class TestReportNext(unittest.TestCase):
    def test_confirmed_review_proposes_next_with_source_and_base(self):
        slots = {"D1-31": {"status": "REVIEW", "session": SESSION, "commit": "a" * 40, "report": "r"},
                 "D1-32": blank()}
        s = source("dev", 0, slots)
        out = after_report(registry(s), load_factory({"dev": s}), SESSION)
        self.assertEqual(out["status"], "next")
        self.assertEqual(out["proposal"], {"source": "dev", "task": "D1-32", "base": "b" * 40, "ref": None})
        self.assertEqual(out["unknown"], [])

    def test_confirmed_blocked_also_proposes(self):
        slots = {"D1-31": {"status": "BLOCKED", "session": SESSION, "commit": "", "report": "why"},
                 "D1-32": blank()}
        s = source("dev", 0, slots)
        out = after_report(registry(s), load_factory({"dev": s}), SESSION)
        self.assertEqual(out["status"], "next")

    def test_stale_report_proposes_nothing(self):
        slots = {"D1-31": {"status": "CLAIMED", "session": SESSION, "commit": "", "report": ""},
                 "D1-32": blank()}
        s = source("dev", 0, slots)
        out = after_report(registry(s), load_factory({"dev": s}), SESSION)
        self.assertEqual(out["status"], "stale")
        self.assertIsNone(out["proposal"])

    def test_foreign_review_does_not_unlock(self):
        slots = {"D1-31": {"status": "REVIEW", "session": OTHER, "commit": "a" * 40, "report": "r"},
                 "D1-32": blank()}
        s = source("dev", 0, slots)
        out = after_report(registry(s), load_factory({"dev": s}), SESSION)
        self.assertEqual(out["status"], "stale")

    def test_zero_candidates_is_none_not_error(self):
        slots = {"D1-31": {"status": "REVIEW", "session": SESSION, "commit": "a" * 40, "report": "r"},
                 "D1-32": {"status": "CLAIMED", "session": OTHER, "commit": "", "report": ""}}
        s = source("dev", 0, slots)
        out = after_report(registry(s), load_factory({"dev": s}), SESSION)
        self.assertEqual(out["status"], "none")
        self.assertEqual(out["unknown"], [])

    def test_unreadable_source_is_unknown_but_still_proposes(self):
        good = source("dev", 0, {"D1-31": {"status": "REVIEW", "session": SESSION,
                                             "commit": "a" * 40, "report": "r"}, "D1-32": blank()})
        bad = {"id": "acc", "type": "cas", "stage": "ACTIVE", "priority": -10}
        def load(s):
            if s["id"] == "acc":
                raise OSError("down")
            return good["plan"], good["state"]
        out = after_report(registry(bad, good), load, SESSION)
        self.assertEqual(out["status"], "next")
        self.assertEqual(out["unknown"], ["acc"])

    def test_no_mutation_and_bad_session(self):
        s = source("dev", 0, {"D1-31": blank(), "D1-32": blank()})
        reg = registry(s)
        snap = copy.deepcopy(reg)
        after_report(reg, load_factory({"dev": s}), SESSION)
        self.assertEqual(reg, snap)
        with self.assertRaises(ValueError):
            after_report(reg, load_factory({"dev": s}), "")


if __name__ == "__main__":
    unittest.main()
