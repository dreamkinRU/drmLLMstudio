import unittest
from task_dag import layers

def node(key,deps=()):
    return {"id":key,"depends_on":list(deps),"request":{"schema":1,"task":"core-tests","runs":1,"timeout_seconds":60}}

class DagTests(unittest.TestCase):
    def test_layers(self):
        self.assertEqual(layers({"schema":1,"tasks":[node("c",["a","b"]),node("b"),node("a")]}),[["a","b"],["c"]])
    def test_invalid(self):
        for tasks in ([node("a",["a"])],[node("a",["b"]),node("b",["a"])],[node("a",["missing"])],[node("a"),node("a")]):
            with self.assertRaises(ValueError):
                layers({"schema":1,"tasks":tasks})
