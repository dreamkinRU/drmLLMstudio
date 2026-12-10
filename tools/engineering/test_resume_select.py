import unittest
from resume_select import Task, select

class SelectTests(unittest.TestCase):
    def test_independent(self):
        a=Task(1,frozenset({"core"}))
        b=Task(2,frozenset({"core"}))
        c=Task(3,frozenset({"docs"}))
        self.assertEqual(select([a,b,c],[a],set()),c)
    def test_dependency(self):
        a=Task(2,frozenset({"docs"}),frozenset({1}))
        self.assertIsNone(select([a],[],set()))
        self.assertEqual(select([a],[],{1}),a)
    def test_unknown_scope(self):
        self.assertIsNone(select([Task(2,frozenset({"docs"}))],[Task(1,frozenset())],set()))
    def test_global_scope(self):
        self.assertIsNone(select([Task(2,frozenset({"*"}))],[Task(1,frozenset({"core"}))],set()))
