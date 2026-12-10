import tempfile
import unittest
from pathlib import Path
from batch_runner import Operation
from durable_cycle import execute_cycle

class DurableCycleTests(unittest.TestCase):
    def test_independent_invocations_resume_without_repeating_mutations(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "state.json"
            remote = set()
            mutations = []
            def apply(key):
                mutations.append(key)
                remote.add(key)
            ops = [Operation(key, lambda k=key: apply(k),
                             lambda k=key: k in remote) for key in ("a", "b")]
            first, _ = execute_cycle(ops, path, 5)
            self.assertEqual(first["completed"], ["a"])
            second, _ = execute_cycle(ops, path, 5)
            self.assertEqual(second["completed"], ["a", "b"])
            third, used = execute_cycle(ops, path, 5)
            self.assertEqual(third, second)
            self.assertEqual(used, 0)
            self.assertEqual(mutations, ["a", "b"])
