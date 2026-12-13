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


class ContentionTests(unittest.TestCase):
    def test_other_process_cannot_enter_locked_cycle(self):
        import subprocess
        import sys
        from durable_cycle import exclusive_checkpoint
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "state.json"
            script = ("from durable_cycle import exclusive_checkpoint; "
                      "import sys; "
                      "lock=exclusive_checkpoint(sys.argv[1]); lock.__enter__()")
            args = [sys.executable, "-c", script, str(path)]
            cwd = str(Path(__file__).resolve().parent)
            with exclusive_checkpoint(path):
                blocked = subprocess.run(args, cwd=cwd, capture_output=True, timeout=10)
                self.assertNotEqual(blocked.returncode, 0)
                self.assertIn(b"Error", blocked.stderr)
            released = subprocess.run(args, cwd=cwd, capture_output=True, timeout=10)
            self.assertEqual(released.returncode, 0, released.stderr)


class CrashRecoveryTests(unittest.TestCase):
    def test_abrupt_exit_after_mutation_recovers_without_duplicate(self):
        import subprocess
        import sys
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "state.json"
            marker = Path(root) / "remote.txt"
            script = """
import os
import sys
from pathlib import Path
from batch_runner import Operation
from durable_cycle import execute_cycle
path, marker = map(Path, sys.argv[1:])
def apply():
    with marker.open("a") as stream:
        stream.write("mutation\\n")
        stream.flush()
        os.fsync(stream.fileno())
    os._exit(73)
execute_cycle([Operation("a", apply, marker.exists)], path, 5)
"""
            result = subprocess.run([sys.executable, "-c", script, str(path),
                                     str(marker)], cwd=Path(__file__).resolve().parent,
                                    capture_output=True, timeout=10)
            self.assertEqual(result.returncode, 73, result.stderr)
            def unexpected():
                self.fail("duplicate mutation")
            state, _ = execute_cycle([Operation("a", unexpected, marker.exists)],
                                     path, 5)
            self.assertEqual(state["completed"], ["a"])
            self.assertEqual(marker.read_text().splitlines(), ["mutation"])
