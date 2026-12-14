import unittest
from batch_runner import Operation, run_block

class FaultTests(unittest.TestCase):
    def test_committed_then_disconnected(self):
        remote=set()
        def apply():
            remote.add("x")
            raise ConnectionError("lost response")
        checkpoints=[]
        done,calls=run_block([Operation("x",apply,lambda:"x" in remote)],set(),checkpoints.append)
        self.assertEqual(done,{"x"})
        self.assertEqual(calls,4)
        self.assertEqual(checkpoints,[["x"]])
    def test_uncommitted_timeout(self):
        def apply():
            raise TimeoutError()
        checkpoints=[]
        with self.assertRaisesRegex(RuntimeError,"unverified"):
            run_block([Operation("x",apply,lambda:False)],set(),checkpoints.append)
        self.assertEqual(checkpoints,[])
