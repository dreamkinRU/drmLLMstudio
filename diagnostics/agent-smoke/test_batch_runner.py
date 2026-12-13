import unittest
from batch_runner import Operation, run_block

class RunnerTests(unittest.TestCase):
    def test_independent_after_timeout(self):
        remote=set()
        failures=[]
        def fail():
            raise TimeoutError()
        ops=[Operation("a",fail,lambda:False),
             Operation("b",lambda:remote.add("b"),lambda:"b" in remote)]
        done,calls=run_block(ops,set(),lambda _:None,on_failure=lambda k,e:failures.append(k))
        self.assertEqual(done,{"b"})
        self.assertEqual(failures,["a"])
        self.assertLessEqual(calls,10)

    def test_legacy_interface(self):
        with self.assertRaises(RuntimeError):
            run_block([Operation("a",lambda:None,lambda:False)],set(),lambda _:None)

    def test_lost_response(self):
        remote=set()
        def apply():
            remote.add("a")
            raise ConnectionError()
        done,calls=run_block([Operation("a",apply,lambda:"a" in remote)],set(),lambda _:None)
        self.assertEqual((done,calls),({"a"},4))

    def test_budget(self):
        for budget in range(4,11):
            remote=set()
            done=set()
            ops=[Operation(str(i),lambda i=i:remote.add(i),lambda i=i:i in remote) for i in range(20)]
            while len(done)<20:
                old=len(done)
                done,calls=run_block(ops,done,lambda _:None,budget)
                self.assertGreater(len(done),old)
                self.assertLessEqual(calls,budget)

    def test_checkpoint_failure(self):
        remote=set()
        op=Operation("a",lambda:remote.add("a"),lambda:"a" in remote)
        def fail(_):
            raise OSError()
        with self.assertRaises(OSError):
            run_block([op],set(),fail)
        self.assertEqual(run_block([op],set(),lambda _:None),({"a"},2))

if __name__=="__main__":
    unittest.main()
