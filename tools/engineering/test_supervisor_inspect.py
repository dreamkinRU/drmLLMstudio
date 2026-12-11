from pathlib import Path
import tempfile
import unittest
from supervisor_inspect import inspect_pending
from supervisor_state import Ledger
from process_supervisor import UncertainExecution


class InspectTests(unittest.TestCase):
    def test_missing_ledger_does_not_create_one(self):
        with tempfile.TemporaryDirectory() as root:
            self.assertEqual(inspect_pending(root)["status"], "no_ledger")
            self.assertEqual(list(Path(root).iterdir()), [])

    def test_pending_inspection_preserves_quarantine(self):
        with tempfile.TemporaryDirectory() as root:
            ledger = Ledger(root)
            identity = ledger.begin()
            plan = Path(root) / ("execution-" + identity) / "plan-test"
            plan.mkdir(parents=True)
            (plan / "summary.json").touch()
            result = inspect_pending(root)
            self.assertEqual(result["execution_id"], identity)
            self.assertTrue(result["plans"][0]["report_present"])
            self.assertFalse(result["plans"][0]["journal_present"])
            with self.assertRaises(UncertainExecution):
                ledger.begin()

    def test_admission_evidence_survives_restart(self):
        with tempfile.TemporaryDirectory() as root:
            evidence = {"schema": 1, "revision": "abc", "plan_sha256": "digest"}
            identity = Ledger(root).begin(evidence=evidence)
            result = inspect_pending(root)
            self.assertEqual(result["execution_id"], identity)
            self.assertEqual(result["admission_evidence"], evidence)
