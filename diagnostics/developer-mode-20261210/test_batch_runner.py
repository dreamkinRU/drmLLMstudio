import unittest
from batch_runner import Operation, run_block

class RunnerTests(unittest.TestCase):
    def test_resume(self):
        remote = set()
        saved = []
        ops = [Operation(str(i), lambda i=i: remote.add(i),
                         lambda i=i: i in remote) for i in range(5)]
        done = set()
        while len(done) < len(ops):
            done, calls = run_block(ops, done, lambda x: saved.append(x))
            self.assertLessEqual(calls, 10)
        self.assertEqual(len(remote), 5)

    def test_ambiguous_write_recovery(self):
        remote = {"a"}
        def forbidden():
            self.fail("duplicate write")
        done, calls = run_block([Operation("a", forbidden, lambda: "a" in remote)],
                                set(), lambda x: None)
        self.assertEqual(done, {"a"})

if __name__ == "__main__":
    unittest.main()
