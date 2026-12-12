import unittest
from unittest.mock import patch
from resume_cycle import cycle
from resume_recovery import Decision
from resume_select import Task, select

class CycleTests(unittest.TestCase):
    def setUp(self):
        self.a=Task(1,frozenset({"core"}))
        self.b=Task(2,frozenset({"docs"}))
    @patch("resume_cycle.recover",return_value=Decision("READY","next"))
    def test_waiting_selects_independent(self, recovery):
        result=cycle(None,None,[self.a,self.b],[self.a],set(),{})
        self.assertEqual((result.status,result.next_task),("READY",2))
    @patch("resume_cycle.recover",return_value=Decision("BLOCKED","verify"))
    def test_pending_blocks_selection(self,recovery):
        self.assertEqual(cycle(None,None,[self.b],[],set(),{}).status,"BLOCKED")
    @patch("resume_cycle.recover",return_value=Decision("READY","next"))
    def test_failed_ci(self,recovery):
        checks={1:("a"*40,["test"],[{"head_sha":"a"*40,"name":"test","id":1,"status":"completed","conclusion":"failure"}])}
        self.assertEqual(cycle(None,None,[self.b],[self.a],set(),checks).status,"FAILED")
    def test_nested_scope(self):
        self.assertIsNone(select([Task(2,frozenset({"CORE/sub"}))],[self.a],set()))
    def test_invalid_scope(self):
        self.assertIsNone(select([Task(2,frozenset({"core/../docs"}))],[],set()))
