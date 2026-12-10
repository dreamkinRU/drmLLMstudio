import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from checkpoint_store import CheckpointStore
from batch_runner import Operation, run_cycle

class StoreTests(unittest.TestCase):
    def test_restart_after_mutation(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "state.json"
            store = CheckpointStore(path)
            remote = set()
            def apply():
                remote.add("a")
                raise KeyboardInterrupt()
            op = Operation("a", apply, lambda: "a" in remote)
            with self.assertRaises(KeyboardInterrupt):
                run_cycle([op], store.load(), store.save, 5)
            reopened = CheckpointStore(path)
            state, _ = run_cycle([op], reopened.load(), reopened.save, 5)
            self.assertEqual(state["completed"], ["a"])
            self.assertEqual(reopened.load(), state)

    def test_replace_failure_preserves_previous_state(self):
        with tempfile.TemporaryDirectory() as root:
            store = CheckpointStore(Path(root) / "state.json")
            store.save({"cursor": 1})
            with patch("checkpoint_store.os.replace", side_effect=OSError("failure")):
                with self.assertRaises(OSError):
                    store.save({"cursor": 2})
            self.assertEqual(store.load(), {"cursor": 1})
            self.assertEqual(len(list(Path(root).iterdir())), 1)
