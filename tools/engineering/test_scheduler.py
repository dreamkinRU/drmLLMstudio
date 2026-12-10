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


    def test_reverse_order_blocked_chain(self):
        launched=[]
        def worker(key,request):
            launched.append(key)
            return 1
        result=execute({"schema":1,"tasks":[node("z"),node("m",["z"]),node("a",["m"])]},worker)
        self.assertEqual(launched,["z"])
        self.assertEqual(result["tasks"]["a"]["status"],"blocked")
        self.assertEqual(result["tasks"]["m"]["status"],"blocked")

    def test_worker_limit(self):
        lock=threading.Lock()
        active=0
        peak=0
        barrier=threading.Barrier(2)
        def worker(key,request):
            nonlocal active,peak
            with lock:
                active+=1
                peak=max(peak,active)
            barrier.wait(timeout=5)
            with lock:
                active-=1
            return 0
        result=execute({"schema":1,"tasks":[node(k) for k in "abcd"]},worker,2)
        self.assertTrue(result["valid"])
        self.assertEqual(peak,2)


    def test_result_persisted_before_dependent_starts(self):
        saved={}
        def worker(key,request):
            if key=="b":
                self.assertEqual(saved["a"]["status"],"passed")
            return 0
        result=execute({"schema":1,"tasks":[node("a"),node("b",["a"])]},
                       worker,on_result=lambda k,r:saved.update({k:r}))
        self.assertTrue(result["valid"])
        self.assertEqual(saved,result["tasks"])


    def test_persistence_failure_prevents_dependent_execution(self):
        launched=[]
        def worker(key,request):
            launched.append(key)
            return 0
        def persist(key,result):
            raise OSError("disk unavailable")
        with self.assertRaisesRegex(OSError,"disk unavailable"):
            execute({"schema":1,"tasks":[node("a"),node("b",["a"])]},
                    worker,on_result=persist)
        self.assertEqual(launched,["a"])


    def test_verified_recovery_skips_completed_task(self):
        launched=[]
        saved={"a":{"status":"passed","exit_code":0}}
        plan={"schema":1,"tasks":[node("a"),node("b",["a"])]}
        def worker(key,request):
            launched.append(key)
            return 0
        result=execute(plan,worker,recovered=saved,verify_recovered=lambda *_:True)
        self.assertTrue(result["valid"])
        self.assertEqual(launched,["b"])

    def test_recovery_rejects_unverified_or_missing_dependency(self):
        plan={"schema":1,"tasks":[node("a"),node("b",["a"])]}
        for key,verify in (("a",False),("b",True)):
            with self.subTest(key=key),self.assertRaises(ValueError):
                execute(plan,lambda *_:self.fail("worker launched"),
                        recovered={key:{"status":"passed","exit_code":0}},
                        verify_recovered=lambda *_:verify)


    def test_cancel_stops_pending_and_dependent_tasks(self):
        cancel=threading.Event()
        launched=[]
        saved={}
        def worker(key,request):
            launched.append(key)
            cancel.set()
            return 0
        plan={"schema":1,"tasks":[node("a"),node("b"),node("c",["a"])]}
        result=execute(plan,worker,1,cancel=cancel,on_result=lambda k,r:saved.update({k:r}))
        self.assertEqual(launched,["a"])
        self.assertEqual(result["tasks"],{"a":{"status":"passed","exit_code":0},"b":{"status":"cancelled"},"c":{"status":"cancelled"}})
        self.assertEqual(saved,result["tasks"])
        self.assertFalse(result["valid"])

    def test_pre_cancelled_plan_launches_nothing(self):
        cancel=threading.Event()
        cancel.set()
        result=execute({"schema":1,"tasks":[node("a")]},lambda *_:self.fail("launched"),cancel=cancel)
        self.assertEqual(result["tasks"],{"a":{"status":"cancelled"}})


    def test_cancel_between_submission_and_worker_entry(self):
        from unittest.mock import patch
        from concurrent.futures import ThreadPoolExecutor
        cancel=threading.Event()
        original=ThreadPoolExecutor.submit
        def submit(pool,fn,*args,**kwargs):
            cancel.set()
            return original(pool,fn,*args,**kwargs)
        with patch("scheduler.ThreadPoolExecutor.submit",new=submit):
            result=execute({"schema":1,"tasks":[node("a")]},lambda *_:self.fail("launched"),cancel=cancel)
        self.assertEqual(result["tasks"],{"a":{"status":"cancelled"}})
