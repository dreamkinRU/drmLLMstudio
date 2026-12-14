import unittest
from progress_gate import Cycle, next_action

class GateTests(unittest.TestCase):
    def test_switch(self):
        self.assertEqual(next_action(Cycle(("a","b"),("a",),(),("a",))),("execute","b"))
    def test_restart(self):
        self.assertEqual(next_action(Cycle(("a",),("a",),(),())),("restart_cycle",None))
    def test_complete(self):
        self.assertEqual(next_action(Cycle(("a",),("a",),("a",),())),("complete",None))
    def test_blocked(self):
        self.assertEqual(next_action(Cycle(("a",),("a",),(),("a",))),("report_blocked",None))
