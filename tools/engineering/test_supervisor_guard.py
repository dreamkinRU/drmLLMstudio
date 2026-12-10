import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch
from supervisor_guard import guarded_execute
from process_supervisor import UncertainExecution


class GuardTests(unittest.TestCase):
    def test_confirmed_result_clears_marker(self):
        with tempfile.TemporaryDirectory() as root:
            self.assertEqual(guarded_execute(root, lambda: 7), 7)
            self.assertFalse((Path(root) / ".supervisor-pending").exists())

    def test_failure_blocks_new_executor(self):
        with tempfile.TemporaryDirectory() as root:
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, Mock(side_effect=RuntimeError("lost")))
            retry = Mock()
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, retry)
            retry.assert_not_called()

    def test_existing_empty_marker_blocks_execution(self):
        with tempfile.TemporaryDirectory() as root:
            (Path(root) / ".supervisor-pending").touch()
            retry = Mock()
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, retry)
            retry.assert_not_called()

    def test_failed_confirmation_preserves_quarantine(self):
        with tempfile.TemporaryDirectory() as root:
            with patch("supervisor_guard.Ledger.confirm", side_effect=OSError("commit failed")):
                with self.assertRaises(UncertainExecution):
                    guarded_execute(root, lambda: 7)
            self.assertTrue((Path(root) / ".supervisor-state.sqlite3").exists())
            retry = Mock()
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, retry)
            retry.assert_not_called()

    def test_bound_result_matches_directory(self):
        with tempfile.TemporaryDirectory() as root:
            def execute(identity):
                dest = Path(root) / ("execution-" + identity) / "plan-test"
                dest.mkdir(parents=True)
                return {"recovery_directory": str(dest)}
            result = guarded_execute(root, execute, bind_id=True)
            self.assertEqual(Path(result["recovery_directory"]).parent.name,
                             "execution-" + result["execution_id"])

    def test_foreign_directory_quarantines(self):
        with tempfile.TemporaryDirectory() as root:
            foreign = Path(root) / "foreign"
            foreign.mkdir()
            def execute(identity):
                (Path(root) / ("execution-" + identity)).mkdir()
                return {"recovery_directory": str(foreign)}
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, execute, bind_id=True)
            retry = Mock()
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, retry)
            retry.assert_not_called()

    def test_missing_directory_quarantines(self):
        with tempfile.TemporaryDirectory() as root:
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, lambda identity: {"valid": True}, bind_id=True)

    def test_prelaunch_cancel_can_confirm(self):
        with tempfile.TemporaryDirectory() as root:
            result = guarded_execute(root, lambda identity: {"status": "cancelled"}, bind_id=True)
            self.assertIn("execution_id", result)
            self.assertEqual(guarded_execute(root, lambda: 7), 7)
