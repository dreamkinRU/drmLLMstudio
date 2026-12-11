import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from execution_journal import identity
from supervisor_state import Ledger
from supervisor_review import review_pending
from process_supervisor import UncertainExecution


class ReviewTests(unittest.TestCase):
    def test_review_preserves_quarantine(self):
        plan = {"tasks": [{"id": "a"}]}
        with tempfile.TemporaryDirectory() as root:
            ledger = Ledger(root)
            eid = ledger.begin(evidence=identity(plan, "revision"))
            dest = Path(root) / ("execution-" + eid) / "plan-test"
            dest.mkdir(parents=True)
            with patch("supervisor_review.read_published_report", return_value={"commit": "revision"}), patch("supervisor_review.verify_terminal") as verify:
                result = review_pending(root, plan)
                self.assertFalse(result["quarantine_released"])
                verify.assert_called_once()
            self.assertEqual(ledger.pending(), eid)
            with self.assertRaises(UncertainExecution):
                ledger.begin()

    def test_wrong_plan_rejected(self):
        with tempfile.TemporaryDirectory() as root:
            Ledger(root).begin(evidence=identity({"tasks": []}, "revision"))
            with self.assertRaises(ValueError):
                review_pending(root, {"tasks": [{"id": "other"}]})

    def test_wrong_revision_rejected(self):
        plan = {"tasks": []}
        with tempfile.TemporaryDirectory() as root:
            eid = Ledger(root).begin(evidence=identity(plan, "revision"))
            (Path(root) / ("execution-" + eid) / "plan-test").mkdir(parents=True)
            with patch("supervisor_review.read_published_report", return_value={"commit": "other"}):
                with self.assertRaises(ValueError):
                    review_pending(root, plan)
