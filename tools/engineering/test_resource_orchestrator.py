import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
from resource_policy import Policy
from orchestrator import run

class ResourceOrchestratorTests(unittest.TestCase):
    def test_timeout_cleanup_and_budget(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.run(["git","init",str(root)],check=True,capture_output=True)
            subprocess.run(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","init"],check=True,capture_output=True)
            before=subprocess.check_output(["git","-C",str(root),"worktree","list","--porcelain"])
            request={"schema":1,"task":"web-gateway-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request}]}
            def fake(command,cwd,policy,cancel,parent,stream=None):
                self.assertNotEqual(cwd,root)
                self.assertEqual(policy.memory_bytes,512*1024**2)
                self.assertEqual(policy.cpu_percent,40)
                self.assertEqual(policy.max_processes,16)
                return {"status":"timeout","exit_code":None}
            with patch("orchestrator.bounded_run",side_effect=fake):
                result,dest=run(plan,root,Path(d)/"out",2,policy=Policy(1024**3,80,32,10))
            self.assertFalse(result["valid"])
            self.assertEqual(result["tasks"]["a"]["resource_outcome"]["status"],"timeout")
            self.assertEqual(json.loads((dest/"summary.json").read_text()),result)
            self.assertEqual(subprocess.check_output(["git","-C",str(root),"worktree","list","--porcelain"]),before)


    def test_bounded_resume_real_executor(self):
        import os
        import sys
        from scheduler import execute
        parent=os.environ.get("DRM_TEST_CGROUP_PARENT")
        if sys.platform=="linux" and not parent:
            self.skipTest("delegated cgroup required")
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            target=root/"apps/web-lite/gateway/gateway.test.mjs"
            target.parent.mkdir(parents=True)
            target.write_text("import test from 'node:test'; test('smoke',()=>{});",encoding="utf-8")
            subprocess.check_call(["git","init",str(root)])
            subprocess.check_call(["git","-C",str(root),"add","."])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","-m","fixture"])
            request={"schema":1,"task":"web-gateway-tests","runs":1,"timeout_seconds":30}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request},{"id":"b","depends_on":["a"],"request":request}]}
            output=Path(d)/"out"
            policy=Policy(1024**3,80,32,60)
            def interrupted(plan,worker,workers,**kwargs):
                def record(key,row):
                    kwargs["on_result"](key,row)
                    self.assertEqual(row["status"],"passed")
                    raise KeyboardInterrupt()
                return execute(plan,worker,workers,on_result=record)
            with patch("orchestrator.execute",side_effect=interrupted):
                with self.assertRaises(KeyboardInterrupt):
                    run(plan,root,output,1,policy=policy,cgroup_parent=parent)
            source=next(output.glob("plan-*"))
            result,dest=run(plan,root,output,1,policy=policy,cgroup_parent=parent,resume=source)
            self.assertTrue(result["valid"])
            self.assertFalse((source/"task-62").exists())
            for key in ("a","b"):
                self.assertEqual(result["tasks"][key]["resource_outcome"]["status"],"passed")


    def test_real_bounded_process_cancellation(self):
        import os
        import sys
        import threading
        import time
        from resource_controller import run as bounded
        parent=os.environ.get("DRM_TEST_CGROUP_PARENT")
        if sys.platform=="linux" and not parent:
            self.skipTest("delegated cgroup required")
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            marker=root/"started"
            event=threading.Event()
            observed=[]
            def cancel_after_start():
                deadline=time.monotonic()+15
                while time.monotonic()<deadline:
                    if marker.exists():
                        observed.append(True)
                        event.set()
                        return
                    time.sleep(.02)
                event.set()
            watcher=threading.Thread(target=cancel_after_start)
            watcher.start()
            try:
                result=bounded([sys.executable,"-c","import pathlib,time; pathlib.Path('started').touch(); time.sleep(60)"],
                               root,Policy(1024**3,80,32,30),event,parent)
            finally:
                event.set()
                watcher.join(timeout=16)
            self.assertEqual(observed,[True])
            self.assertEqual(result["status"],"cancelled")


    def test_cancelled_process_tree_stops_heartbeat(self):
        import os, sys, threading, time
        from resource_controller import run as bounded
        parent=os.environ.get("DRM_TEST_CGROUP_PARENT")
        if sys.platform=="linux" and not parent:
            self.skipTest("delegated cgroup required")
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            heartbeat=root/"heartbeat"
            event=threading.Event()
            child="import time,pathlib; p=pathlib.Path('heartbeat'); exec('while True:\\n with p.open(\\'ab\\') as f: f.write(b\\'x\\')\\n time.sleep(.05)')"
            command=[sys.executable,"-c","import subprocess,sys,time; subprocess.Popen([sys.executable,'-c',sys.argv[1]]); time.sleep(60)",child]
            def watch():
                deadline=time.monotonic()+15
                while time.monotonic()<deadline:
                    if heartbeat.exists() and heartbeat.stat().st_size>=3:
                        break
                    time.sleep(.05)
                event.set()
            watcher=threading.Thread(target=watch)
            watcher.start()
            try:
                result=bounded(command,root,Policy(1024**3,80,32,30),event,parent)
            finally:
                event.set()
                watcher.join(timeout=16)
            self.assertEqual(result["status"],"cancelled")
            self.assertTrue(heartbeat.exists())
            size=heartbeat.stat().st_size
            self.assertGreaterEqual(size,3)
            time.sleep(.5)
            self.assertEqual(heartbeat.stat().st_size,size)
