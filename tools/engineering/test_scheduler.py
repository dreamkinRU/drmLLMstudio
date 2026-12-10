import threading
import unittest
from scheduler import execute

def node(key,deps=()):
    return {"id":key,"depends_on":list(deps),"request":{"schema":1,"task":"core-tests","runs":1,"timeout_seconds":60}}

class SchedulerTests(unittest.TestCase):
    def test_parallel_and_blocked(self):
        barrier=threading.Barrier(2)
        def worker(key,request):
            if key in ("a","b"):
                barrier.wait(timeout=10)
            if key=="c":
                self.fail("blocked task launched")
            return 1 if key=="a" else 0
        result=execute({"schema":1,"tasks":[node("a"),node("b"),node("c",["a"]),node("d",["b"])]},worker)
        self.assertEqual({k:v["status"] for k,v in result["tasks"].items()},
                         {"a":"failed","b":"passed","c":"blocked","d":"passed"})
        self.assertFalse(result["valid"])
    def test_preflight(self):
        with self.assertRaises(ValueError):
            execute({"schema":1,"tasks":[node("a",["a"])]},lambda *_: self.fail("worker launched"))
    def test_exception(self):
        def worker(*_):
            raise RuntimeError("private detail")
        result=execute({"schema":1,"tasks":[node("a")]},worker)
        self.assertEqual(result["tasks"]["a"],{"status":"error","error_type":"RuntimeError"})


    def test_ready_dependency_does_not_wait_for_unrelated_task(self):
        released=threading.Event()
        def worker(key,request):
            if key=="b":
                return 0 if released.wait(timeout=5) else 1
            if key=="c":
                released.set()
            return 0
        result=execute({"schema":1,"tasks":[node("a"),node("b"),node("c",["a"])]},worker)
        self.assertTrue(result["valid"])
