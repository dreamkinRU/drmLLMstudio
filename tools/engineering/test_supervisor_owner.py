import tempfile
import unittest
from supervisor_guard import guarded_execute
from supervisor_review import review_pending
from process_supervisor import UncertainExecution


class OwnerTests(unittest.TestCase):
    def test_live_owner_excludes_review(self):
        with tempfile.TemporaryDirectory() as root:
            def execute():
                with self.assertRaises(OSError):
                    review_pending(root, {})
                return 1
            self.assertEqual(guarded_execute(root, execute), 1)

    def test_failed_execution_releases_owner_not_quarantine(self):
        with tempfile.TemporaryDirectory() as root:
            def fail():
                raise RuntimeError("failure")
            with self.assertRaises(UncertainExecution):
                guarded_execute(root, fail)
            with self.assertRaisesRegex(ValueError, "approved plan evidence mismatch"):
                review_pending(root, {})
