import threading
import unittest
from pathlib import Path
from unittest.mock import patch
from process_supervisor import run_pinned_plan


class RevisionTests(unittest.TestCase):
    def test_worker_forwards_revision(self):
        cancel = threading.Event()
        with patch("orchestrator.run", return_value=({"commit": "abc"}, Path("plan-test"))) as run:
            result = run_pinned_plan("repo", "output", None, 1, None, {}, "abc", cancel)
        self.assertEqual(run.call_args.kwargs["expected_revision"], "abc")
        self.assertEqual(result["commit"], "abc")
