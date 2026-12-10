import json
import subprocess
import sys
import unittest
from pathlib import Path
from mcp_bridge import Session

class BridgeTests(unittest.TestCase):
    def test_tools(self):
        session=Session()
        def call(method,params=None):
            return session.dispatch({"jsonrpc":"2.0","id":1,"method":method,"params":params or {}})
        self.assertEqual(call("tools/list")["error"]["code"],-32002)
        self.assertIn("result",call("initialize",{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1"}}))
        self.assertEqual(call("tools/list")["error"]["code"],-32002)
        self.assertIsNone(session.dispatch({"jsonrpc":"2.0","method":"notifications/initialized"}))
        self.assertEqual(call("tools/list")["result"]["tools"][0]["name"],"validate_plan")
        self.assertTrue(call("tools/call",{"name":"validate_plan","arguments":{"plan":{}}})["result"]["isError"])
        self.assertEqual(call("execute")["error"]["code"],-32601)
        self.assertEqual(session.dispatch({"jsonrpc":"2.0","id":True,"method":"ping"})["error"]["code"],-32600)
        self.assertEqual(session.dispatch({"jsonrpc":"2.0","id":1,"method":"ping","params":[]})["error"]["code"],-32602)

    def test_stdio(self):
        path=Path(__file__).with_name("mcp_bridge.py")
        messages=[{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1"}}},
                  {"jsonrpc":"2.0","method":"notifications/initialized"},
                  {"jsonrpc":"2.0","id":2,"method":"tools/list"}]
        result=subprocess.run([sys.executable,str(path)],input="".join(json.dumps(m)+"\n" for m in messages),text=True,capture_output=True,timeout=10,check=True)
        replies=[json.loads(line) for line in result.stdout.splitlines()]
        self.assertEqual([r["id"] for r in replies],[1,2])
        self.assertEqual(replies[1]["result"]["tools"][0]["name"],"validate_plan")
        oversized=subprocess.run([sys.executable,str(path)],input=b"x"*262145,capture_output=True,timeout=10)
        self.assertEqual(oversized.returncode,2)

    def test_approved_execution(self):
        from execution_authorization import Authorization, Principal
        auth=Authorization()
        principal=Principal("trusted-host")
        calls=[]
        session=Session(auth,principal,lambda plan, cancel: calls.append(plan) or {"valid":True})
        session.state="ready"
        plan={"schema":1,"tasks":[{"id":"test","depends_on":[],"request":{"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}}]}
        token=auth.approve(principal,plan,["core-tests"])
        def call(args):
            return session.dispatch({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"execute_plan","arguments":args}})
        self.assertTrue(call({"plan":plan,"approval":token,"principal":"trusted-host"})["result"]["isError"])
        self.assertNotIn("isError",call({"plan":plan,"approval":token})["result"])
        self.assertTrue(call({"plan":plan,"approval":token})["result"]["isError"])
        self.assertEqual(calls,[plan])

    def test_cancel_direct_active_request(self):
        import threading
        entered=threading.Event()
        observed=[]
        def execute(plan, cancel):
            entered.set()
            observed.append(cancel.wait(2))
        session=Session(execute=execute)
        session.state="ready"
        thread=threading.Thread(target=session.run_approved,args=(7,{}))
        thread.start()
        try:
            self.assertTrue(entered.wait(2))
            session.dispatch({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7}})
        finally:
            thread.join(3)
        self.assertFalse(thread.is_alive())
        self.assertEqual(observed,[True])
        self.assertEqual(session._active,{})

    def test_cancel_active_request(self):
        import threading
        from execution_authorization import Authorization, Principal
        auth=Authorization()
        principal=Principal("host")
        started=threading.Event()
        def execute(plan,cancel):
            started.set()
            if not cancel.wait(5):
                raise RuntimeError("cancel not delivered")
            return {"valid":False}
        session=Session(auth,principal,execute)
        session.state="ready"
        plan={"schema":1,"tasks":[{"id":"test","depends_on":[],"request":{"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}}]}
        token=auth.approve(principal,plan,["core-tests"])
        replies=[]
        thread=threading.Thread(target=lambda: replies.append(session.dispatch({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"execute_plan","arguments":{"plan":plan,"approval":token}}})))
        thread.start()
        try:
            self.assertTrue(started.wait(5))
            session.dispatch({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":9}})
        finally:
            thread.join(6)
        self.assertFalse(thread.is_alive())
        self.assertTrue(replies[0]["result"]["isError"])
        self.assertIn("cancelled",replies[0]["result"]["content"][0]["text"])

    def test_bounded_adapter(self):
        import threading
        from unittest.mock import patch
        from resource_policy import Policy
        from mcp_bridge import bounded_executor
        with self.assertRaises(TypeError):
            bounded_executor("repo","output",None)
        policy=Policy(1024*1024*1024,100,32,10)
        cancel=threading.Event()
        with patch("orchestrator.run",return_value=({"valid":True},None)) as run:
            execute=bounded_executor("repo","output",policy)
            self.assertEqual(execute({},cancel),{"valid":True})
            self.assertIs(run.call_args.kwargs["cancel"],cancel)
            self.assertIs(run.call_args.kwargs["policy"],policy)
            cancel.set()
            self.assertEqual(execute({},cancel)["status"],"cancelled")
            self.assertEqual(run.call_count,1)


    def test_rejected_admission_preserves_approval(self):
        import threading
        from execution_authorization import Authorization, Principal
        auth=Authorization()
        principal=Principal("host")
        session=Session(auth,principal,lambda plan,cancel: {"valid":True})
        session.state="ready"
        plan={"schema":1,"tasks":[{"id":"test","depends_on":[],"request":{"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}}]}
        token=auth.approve(principal,plan,["core-tests"])
        message={"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"execute_plan","arguments":{"plan":plan,"approval":token}}}
        session._active[9]=threading.Event()
        self.assertTrue(session.dispatch(message)["result"]["isError"])
        del session._active[9]
        session.close()
        self.assertTrue(session.dispatch(message)["result"]["isError"])
        self.assertEqual(auth.redeem(principal,token,plan,["core-tests"]),plan)


    def test_pre_cancelled_request_preserves_approval(self):
        import threading
        from execution_authorization import Authorization, Principal
        auth=Authorization()
        principal=Principal("host")
        calls=[]
        session=Session(auth,principal,lambda plan,cancel: calls.append(plan))
        session.state="ready"
        plan={"schema":1,"tasks":[{"id":"test","depends_on":[],"request":{"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}}]}
        token=auth.approve(principal,plan,["core-tests"])
        event=threading.Event()
        event.set()
        message={"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"execute_plan","arguments":{"plan":plan,"approval":token}}}
        self.assertTrue(session.dispatch(message,event)["result"]["isError"])
        self.assertEqual(calls,[])
        self.assertEqual(session._active,{})
        self.assertEqual(auth.redeem(principal,token,plan,["core-tests"]),plan)

    def test_cancel_during_redemption_does_not_invoke_executor(self):
        import threading
        event=threading.Event()
        session=Session(execute=lambda *_: self.fail("executor invoked after cancellation"))
        def redeem():
            event.set()
            return {}
        self.assertEqual(session.run_approved(9, {}, event, redeem=redeem),
                         ({"status":"cancelled"}, True))
        self.assertEqual(session._active,{})
