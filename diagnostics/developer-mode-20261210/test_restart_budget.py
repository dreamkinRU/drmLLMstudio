import unittest
from progress_gate import Cycle, next_action

class RestartBudgetTests(unittest.TestCase):
    def test_limit(self):
        for n in range(3):
            self.assertEqual(next_action(Cycle(("a",),("a",),(),(),n)),("restart_cycle",None))
        self.assertEqual(next_action(Cycle(("a",),("a",),(),(),3)),("report_stalled",None))
    def test_independent_work(self):
        self.assertEqual(next_action(Cycle(("a","b"),("a",),(),(),3)),("execute","b"))
    def test_invalid_budget(self):
        with self.assertRaises(ValueError):
            next_action(Cycle((),(),(),()),0)
