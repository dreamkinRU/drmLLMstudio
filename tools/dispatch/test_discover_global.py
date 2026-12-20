"""D1-36: global discovery never fabricates EMPTY; failures are UNKNOWN."""
import copy
import unittest

from discover_global import discover


def cas_source(sid, priority, stage="ACTIVE", cards=("D1-31",), slots=None, stype="cas"):
    plan = {"wave": sid, "base": "f" * 40,
            "cards": [{"id": c, "profile": "Python"} for c in cards]}
    state = {"wave": sid, "slots": slots if slots is not None else
             {c: {"status": "OPEN", "session": "", "commit": "", "report": ""} for c in cards}}
    return {"id": sid, "type": stype, "stage": stage, "priority": priority,
            "plan": plan, "state": state}


def registry(*sources):
    return {"schema": 1, "sources": list(sources)}


class TestDiscoverGlobal(unittest.TestCase):
    def test_candidates_sorted_by_priority(self):
        reg = registry(cas_source("dev", 0, cards=("D1-31",)),
                       cas_source("acc", -10, cards=("D2-17",)))
        out = discover(reg, lambda s: (s["plan"], s["state"]))
        self.assertEqual([(c["source"], c["task"]) for c in out["candidates"]],
                         [("acc", "D2-17"), ("dev", "D1-31")])
        self.assertEqual(out["unknown"], [])

    def test_issues_are_discovery_only_and_gated_inactive(self):
        reg = registry(cas_source("dev", 0),
                       {"id": "github-issues", "type": "issues", "stage": "DISCOVERY_ONLY", "priority": 40},
                       cas_source("reserve", 30, stage="GATED"))
        out = discover(reg, lambda s: (s["plan"], s["state"]))
        self.assertEqual(out["discovery_only"], ["github-issues"])
        self.assertEqual(out["inactive"], ["reserve"])
        self.assertEqual(len(out["candidates"]), 1)

    def test_unreadable_source_is_unknown_not_empty(self):
        reg = registry(cas_source("acc", -10), cas_source("dev", 0))
        def load(s):
            if s["id"] == "acc":
                raise OSError("boom")
            return s["plan"], s["state"]
        out = discover(reg, load)
        self.assertEqual(out["unknown"], ["acc"])
        self.assertEqual([c["task"] for c in out["candidates"]], ["D1-31"])

    def test_duplicate_ids_inside_wave_make_source_unknown(self):
        bad = cas_source("dev", 0, cards=("D1-31", "D1-31"))
        out = discover(registry(bad), lambda s: (s["plan"], s["state"]))
        self.assertEqual(out["unknown"], ["dev"])
        self.assertEqual(out["candidates"], [])

    def test_foreign_claimed_not_a_candidate(self):
        slots = {"D1-31": {"status": "CLAIMED", "session": "vibe-bbb-000000000002",
                           "commit": "", "report": ""}}
        reg = registry(cas_source("dev", 0, slots=slots))
        out = discover(reg, lambda s: (s["plan"], s["state"]))
        self.assertEqual(out["candidates"], [])
        self.assertEqual(out["unknown"], [])

    def test_no_mutation_and_bad_registry_rejected(self):
        reg = registry(cas_source("dev", 0))
        snapshot = copy.deepcopy(reg)
        discover(reg, lambda s: (s["plan"], s["state"]))
        self.assertEqual(reg, snapshot)
        with self.assertRaises(ValueError):
            discover({"sources": "nope"}, lambda s: None)


if __name__ == "__main__":
    unittest.main()
