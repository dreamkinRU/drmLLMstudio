import unittest
from batch_runner import Operation, run_block

class BudgetRegression(unittest.TestCase):
    def test_all_budgets_progress(self):
        for budget in range(4, 11):
            remote, done = set(), set()
            ops = [Operation(str(i), lambda i=i: remote.add(i), lambda i=i: i in remote) for i in range(20)]
            while len(done) < len(ops):
                old = len(done)
                done, calls = run_block(ops, done, lambda _: None, budget)
                self.assertGreater(len(done), old)
                self.assertLessEqual(calls, budget)
    def test_reject_three(self):
        with self.assertRaises(ValueError):
            run_block([], set(), lambda _: None, 3)
