import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from orchestrator import run

class OrchestratorTests(unittest.TestCase):
    def test_case_distinct_tasks(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.check_call(["git","-C",str(root),"init"])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","init"])
            original=subprocess.run
            def child(args,*a,**kw):
                if len(args)>1 and str(args[1]).endswith("isolated_executor.py"):
                    return subprocess.CompletedProcess(args,0)
                return original(args,*a,**kw)
            request={"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":k,"depends_on":[],"request":request} for k in ("A","a")]}
            with patch("orchestrator.subprocess.run",side_effect=child):
                result,dest=run(plan,root,Path(d)/"output")
            self.assertTrue(result["valid"])
            self.assertEqual(len(list(dest.glob("task-*"))),2)
            self.assertEqual(json.loads((dest/"summary.json").read_text()),result)
            transactions=[json.loads(line) for line in (dest/"execution-transactions.jsonl").read_text().splitlines()]
            self.assertEqual({row["task"] for row in transactions[1:]},{"A","a"})
            self.assertTrue(all(row["result"]["status"]=="passed" and row["files"] for row in transactions[1:]))
            from execution_recovery import recover
            recovered,_=recover(dest,plan,result["commit"])
            self.assertEqual(set(recovered),{"A","a"})
            (dest/"task-41"/"request.json").write_text("changed")
            with self.assertRaisesRegex(ValueError,"artifact verification failed"):
                recover(dest,plan,result["commit"])


    def test_resume_after_interrupted_execution(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.check_call(["git","-C",str(root),"init"])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","init"])
            output=Path(d)/"output"
            request={"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request},
                                      {"id":"b","depends_on":["a"],"request":request}]}
            original=subprocess.run
            launched=[]
            def child(args,*a,**kw):
                if len(args)>1 and str(args[1]).endswith("isolated_executor.py"):
                    launched.append(Path(args[2]).parent.name)
                    return subprocess.CompletedProcess(args,0)
                return original(args,*a,**kw)
            from scheduler import execute
            def interrupted(plan,worker,workers,**kwargs):
                def record(key,row):
                    kwargs["on_result"](key,row)
                    raise KeyboardInterrupt()
                return execute(plan,worker,workers,on_result=record)
            with patch("orchestrator.subprocess.run",side_effect=child):
                with patch("orchestrator.execute",side_effect=interrupted):
                    with self.assertRaises(KeyboardInterrupt):
                        run(plan,root,output,workers=1)
                source=next(output.glob("plan-*"))
                with patch("orchestrator.execute",side_effect=KeyboardInterrupt):
                    with self.assertRaises(KeyboardInterrupt):
                        run(plan,root,output,workers=1,resume=source)
                successor=output/(source/"resume-claimed").read_text().strip()
                self.assertTrue(successor.is_dir())
                self.assertFalse((successor/"task-62").exists())
                result,dest=run(plan,root,output,workers=1,resume=successor)
            self.assertTrue(result["valid"])
            self.assertEqual(launched,["task-61","task-62"])
            self.assertNotEqual(source,dest)
            self.assertFalse((source/"task-62").exists())
            self.assertTrue((dest/"task-61"/"request.json").is_file())
            with self.assertRaisesRegex(ValueError,"already claimed"):
                run(plan,root,output,workers=1,resume=source)


    def test_resume_rejects_uncertain_task(self):
        from execution_journal import append, identity
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.check_call(["git","-C",str(root),"init"])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","init"])
            revision=subprocess.check_output(["git","-C",str(root),"rev-parse","HEAD"],text=True).strip()
            output=Path(d)/"output"
            source=output/"plan-interrupted"
            source.mkdir(parents=True)
            request={"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request}]}
            for name in ("execution-results.jsonl","execution-evidence.jsonl"):
                append(source/name,identity(plan,revision))
            import platform,sys,shutil
            from orchestrator import tool_identity
            (source/"execution-config.json").write_text(json.dumps({"workers":2,"policy":None,"cgroup_parent":None,
                "platform":sys.platform,"machine":platform.machine(),"python":platform.python_version(),
                "node":tool_identity("node"),"cargo":tool_identity("cargo")}))
            (source/"task-61").mkdir()
            with self.assertRaisesRegex(ValueError,"uncertain prior task"):
                run(plan,root,output,resume=source)
            self.assertEqual(list(output.glob("plan-*")),[source])


    def test_real_process_exit_after_durable_result(self):
        import sys
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.check_call(["git","-C",str(root),"init"])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","init"])
            output=Path(d)/"output"
            request={"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request},
                                      {"id":"b","depends_on":["a"],"request":request}]}
            script = """
import os,sys,json,subprocess
from pathlib import Path
from unittest.mock import patch
import orchestrator
from scheduler import execute
root,output=map(Path,sys.argv[1:3])
plan=json.loads(sys.argv[3])
original=subprocess.run
def child(args,*a,**kw):
    if len(args)>1 and str(args[1]).endswith("isolated_executor.py"):
        return subprocess.CompletedProcess(args,0)
    return original(args,*a,**kw)
def interrupted(plan,worker,workers,**kwargs):
    def record(key,row):
        kwargs["on_result"](key,row)
        os._exit(73)
    return execute(plan,worker,workers,on_result=record)
with patch("orchestrator.subprocess.run",side_effect=child),patch("orchestrator.execute",side_effect=interrupted):
    orchestrator.run(plan,root,output,workers=1)
"""
            result=subprocess.run([sys.executable,"-c",script,str(root),str(output),json.dumps(plan)],
                                  cwd=Path(__file__).resolve().parent,capture_output=True,timeout=30)
            self.assertEqual(result.returncode,73,result.stderr)
            source=next(output.glob("plan-*"))
            from execution_recovery import recover
            revision=subprocess.check_output(["git","-C",str(root),"rev-parse","HEAD"],text=True).strip()
            recovered,_=recover(source,plan,revision)
            self.assertEqual(set(recovered),{"a"})
            self.assertFalse((source/"task-62").exists())


    def test_resume_lock_excludes_other_process(self):
        import sys
        from execution_lock import execution_lock
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/".resume.lock"
            script="from execution_lock import execution_lock; from pathlib import Path; import sys\nwith execution_lock(Path(sys.argv[1])): pass"
            args=[sys.executable,"-c",script,str(path)]
            with execution_lock(path):
                result=subprocess.run(args,cwd=Path(__file__).resolve().parent,
                                      capture_output=True,timeout=10)
                self.assertNotEqual(result.returncode,0)
                self.assertIn(b"Error",result.stderr)
            result=subprocess.run(args,cwd=Path(__file__).resolve().parent,
                                  capture_output=True,timeout=10)
            self.assertEqual(result.returncode,0,result.stderr)


    def test_real_gateway_executor_resume(self):
        import shutil
        if shutil.which("node") is None:
            self.fail("node required for real executor regression")
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            target=root/"apps/web-lite/gateway/gateway.test.mjs"
            target.parent.mkdir(parents=True)
            target.write_text("import test from 'node:test'; test('smoke',()=>{});",encoding="utf-8")
            subprocess.check_call(["git","-C",str(root),"init"])
            subprocess.check_call(["git","-C",str(root),"add","."])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","-m","fixture"])
            request={"schema":1,"task":"web-gateway-tests","runs":1,"timeout_seconds":30}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request},{"id":"b","depends_on":["a"],"request":request}]}
            output=Path(d)/"output"
            from scheduler import execute
            def interrupted(plan,worker,workers,**kwargs):
                def record(key,row):
                    kwargs["on_result"](key,row)
                    self.assertEqual(row["status"],"passed")
                    raise KeyboardInterrupt()
                return execute(plan,worker,workers,on_result=record)
            with patch("orchestrator.execute",side_effect=interrupted):
                with self.assertRaises(KeyboardInterrupt):
                    run(plan,root,output,workers=1)
            source=next(output.glob("plan-*"))
            with self.assertRaisesRegex(ValueError,"configuration mismatch"):
                run(plan,root,output,workers=2,resume=source)
            result,dest=run(plan,root,output,workers=1,resume=source)
            self.assertTrue(result["valid"])
            self.assertFalse((source/"task-62").exists())
            self.assertTrue((dest/"task-62"/"results").is_dir())


    def test_transaction_recovery_rejects_torn_record(self):
        from execution_journal import append,identity
        from execution_recovery import recover
        with tempfile.TemporaryDirectory() as d:
            source=Path(d)
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":{"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}}]}
            path=source/"execution-transactions.jsonl"
            append(path,identity(plan,"revision"))
            self.assertEqual(recover(source,plan,"revision"),({},{}))
            with path.open("ab") as stream:
                stream.write(b'{"task":')
            with self.assertRaisesRegex(ValueError,"incomplete transaction"):
                recover(source,plan,"revision")

    def test_transaction_recovery_rejects_duplicate(self):
        from execution_journal import append,identity
        from execution_recovery import recover
        with tempfile.TemporaryDirectory() as d:
            source=Path(d)
            plan={"schema":1,"tasks":[{"id":"a"}]}
            path=source/"execution-transactions.jsonl"
            append(path,identity(plan,"revision"))
            row={"task":"a","result":{"status":"blocked"},"files":None}
            append(path,row)
            append(path,row)
            with self.assertRaisesRegex(ValueError,"invalid transaction task"):
                recover(source,plan,"revision")


    def test_artifact_sync_failure_prevents_terminal_commit(self):
        from execution_recovery import recover
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.check_call(["git","init",str(root)])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","init"])
            output=Path(d)/"output"
            request={"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request}]}
            original=subprocess.run
            def child(args,*a,**kw):
                if len(args)>1 and str(args[1]).endswith("isolated_executor.py"):
                    return subprocess.CompletedProcess(args,0)
                return original(args,*a,**kw)
            with patch("orchestrator.subprocess.run",side_effect=child),patch("orchestrator.sync_artifacts",side_effect=OSError("sync failed")):
                with self.assertRaisesRegex(OSError,"sync failed"):
                    run(plan,root,output)
            source=next(output.glob("plan-*"))
            revision=subprocess.check_output(["git","-C",str(root),"rev-parse","HEAD"],text=True).strip()
            self.assertEqual(recover(source,plan,revision),({},{}))
            with self.assertRaisesRegex(ValueError,"uncertain prior task"):
                run(plan,root,output,resume=source)


    def test_active_execution_rejects_resume(self):
        from execution_lock import execution_lock
        with tempfile.TemporaryDirectory() as d:
            output=Path(d)/"output"
            source=output/"plan-active"
            source.mkdir(parents=True)
            with execution_lock(source/".resume.lock"):
                with self.assertRaises(OSError):
                    run({},Path(d),output,resume=source)
            self.assertFalse((source/"resume-claimed").exists())


    def test_artifact_mutation_during_sync_rejected(self):
        from execution_recovery import recover
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.check_call(["git","init",str(root)])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","init"])
            output=Path(d)/"output"
            request={"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request}]}
            original=subprocess.run
            def child(args,*a,**kw):
                if len(args)>1 and str(args[1]).endswith("isolated_executor.py"):
                    return subprocess.CompletedProcess(args,0)
                return original(args,*a,**kw)
            def mutate(path):
                (path/"request.json").write_text("changed",encoding="utf-8")
            with patch("orchestrator.subprocess.run",side_effect=child),patch("orchestrator.sync_artifacts",side_effect=mutate):
                with self.assertRaisesRegex(ValueError,"artifacts changed"):
                    run(plan,root,output)
            source=next(output.glob("plan-*"))
            revision=subprocess.check_output(["git","-C",str(root),"rev-parse","HEAD"],text=True).strip()
            self.assertEqual(recover(source,plan,revision),({},{}))


    def test_unclaimed_successor_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            output=Path(d)/"output"
            source=output/"plan-source"
            successor=output/"plan-successor"
            source.mkdir(parents=True)
            successor.mkdir()
            (successor/"resume-predecessor").write_text(source.name+"\n",encoding="utf-8")
            with patch("orchestrator._run") as inner:
                with self.assertRaisesRegex(ValueError,"unclaimed resume successor"):
                    run({},Path(d),output,resume=successor)
                inner.assert_not_called()
                run({},Path(d),output,resume=source)
                inner.assert_called_once()
                (source/"resume-claimed").write_text(successor.name+"\n",encoding="utf-8")
                run({},Path(d),output,resume=successor)
                self.assertEqual(inner.call_count,2)
                with self.assertRaisesRegex(ValueError,"already claimed"):
                    run({},Path(d),output,resume=source)


    def test_process_exit_before_successor_claim(self):
        import sys
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.check_call(["git","init",str(root)])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","init"])
            output=Path(d)/"output"
            request={"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request}]}
            with patch("orchestrator.execute",side_effect=KeyboardInterrupt):
                with self.assertRaises(KeyboardInterrupt):
                    run(plan,root,output)
            source=next(output.glob("plan-*"))
            script="""
import os,sys,json
from pathlib import Path
from unittest.mock import patch
import orchestrator
root,output,source=map(Path,sys.argv[1:4])
original=os.replace
def replace(a,b):
    if Path(b).name=="resume-claimed":
        os._exit(73)
    return original(a,b)
with patch("orchestrator.os.replace",side_effect=replace):
    orchestrator.run(json.loads(sys.argv[4]),root,output,resume=source)
"""
            result=subprocess.run([sys.executable,"-c",script,str(root),str(output),str(source),json.dumps(plan)],
                                  cwd=Path(__file__).resolve().parent,capture_output=True,timeout=30)
            self.assertEqual(result.returncode,73,result.stderr)
            successor=next(p for p in output.glob("plan-*") if p!=source)
            self.assertFalse((source/"resume-claimed").exists())
            with self.assertRaisesRegex(ValueError,"unclaimed resume successor"):
                run(plan,root,output,resume=successor)
            with patch("orchestrator.execute",side_effect=KeyboardInterrupt):
                with self.assertRaises(KeyboardInterrupt):
                    run(plan,root,output,resume=source)
            self.assertNotEqual((source/"resume-claimed").read_text().strip(),successor.name)


    def test_concurrent_resume_admission(self):
        import sys
        with tempfile.TemporaryDirectory() as d:
            output=Path(d)/"output"
            source=output/"plan-source"
            source.mkdir(parents=True)
            script="""
import sys,time
from pathlib import Path
from unittest.mock import patch
import orchestrator
source=Path(sys.argv[1])
def hold(*args, **kwargs):
    (source/"entered").touch()
    deadline=time.monotonic()+15
    while not (source/"release").exists():
        if time.monotonic()>deadline:
            raise TimeoutError("release missing")
        time.sleep(.02)
with patch("orchestrator._run",side_effect=hold):
    orchestrator.run({},source.parent,source.parent,resume=source)
"""
            import time
            args=[sys.executable,"-c",script,str(source)]
            cwd=Path(__file__).resolve().parent
            first=subprocess.Popen(args,cwd=cwd,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
            try:
                deadline=time.monotonic()+10
                while not (source/"entered").exists():
                    if first.poll() is not None or time.monotonic()>deadline:
                        self.fail("first resume did not acquire lock")
                    time.sleep(.02)
                second=subprocess.run(args,cwd=cwd,capture_output=True,timeout=10)
                self.assertNotEqual(second.returncode,0)
                self.assertIn(b"Error",second.stderr)
            finally:
                (source/"release").touch()
                try:
                    _,err=first.communicate(timeout=10)
                except subprocess.TimeoutExpired:
                    first.kill()
                    first.communicate()
                    raise
            self.assertEqual(first.returncode,0,err)


    def test_resume_pre_cancelled_plan(self):
        import threading
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            subprocess.check_call(["git","init",str(root)])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","fixture"])
            output=Path(d)/"output"
            request={"schema":1,"task":"core-tests","runs":1,"timeout_seconds":10}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request}]}
            event=threading.Event()
            event.set()
            result,source=run(plan,root,output,1,cancel=event)
            self.assertEqual(result["tasks"],{"a":{"status":"cancelled"}})
            self.assertFalse(list(source.glob("task-*")))
            event.clear()
            original=subprocess.run
            launched=[]
            def dispatch(command,*args,**kwargs):
                if len(command)>1 and Path(command[1]).name=="isolated_executor.py":
                    launched.append(command)
                    return subprocess.CompletedProcess(command,0)
                return original(command,*args,**kwargs)
            with patch("orchestrator.subprocess.run",side_effect=dispatch):
                result,dest=run(plan,root,output,1,cancel=event,resume=source)
            self.assertTrue(result["valid"])
            self.assertEqual(len(launched),1)
            self.assertTrue((dest/"task-61").is_dir())
            self.assertFalse(list(source.glob("task-*")))


    def test_report_publication_replace_failure_preserves_previous_file(self):
        from orchestrator import publish_bytes
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            path=root/"summary.json"
            path.write_bytes(b"old")
            with patch("orchestrator.os.replace",side_effect=OSError("injected")):
                with self.assertRaises(OSError):
                    publish_bytes(path,b"new")
            self.assertEqual(path.read_bytes(),b"old")
            self.assertEqual(list(root.iterdir()),[path])
            publish_bytes(path,b"new")
            self.assertEqual(path.read_bytes(),b"new")


    def test_published_report_requires_matching_index_and_cas(self):
        from orchestrator import read_published_report, publish_bytes
        from cas import BlobStore
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            dest=root/"plan-report"
            dest.mkdir()
            data=b'{"valid":true}'
            digest=BlobStore(root/"cas").put(data)
            publish_bytes(dest/"summary.json",data)
            with self.assertRaises(FileNotFoundError):
                read_published_report(dest)
            publish_bytes(dest/"artifact-index.json",json.dumps({"schema":1,"summary_sha256":digest}).encode())
            self.assertEqual(read_published_report(dest),{"valid":True})
            publish_bytes(dest/"summary.json",b'{"valid":false}')
            with self.assertRaisesRegex(ValueError,"summary does not match"):
                read_published_report(dest)


    def test_report_process_exit_before_index_publication(self):
        import sys
        from orchestrator import read_published_report, publish_bytes
        from cas import BlobStore
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            dest=root/"plan-report"
            dest.mkdir()
            script="""
import os,sys
from pathlib import Path
from orchestrator import publish_bytes
from cas import BlobStore
dest=Path(sys.argv[1])
data=b'{"valid":true}'
BlobStore(dest.parent/"cas").put(data)
publish_bytes(dest/"summary.json",data)
os._exit(73)
"""
            result=subprocess.run([sys.executable,"-c",script,str(dest)],
                                  cwd=Path(__file__).resolve().parent,capture_output=True,timeout=30)
            self.assertEqual(result.returncode,73,result.stderr)
            with self.assertRaises(FileNotFoundError):
                read_published_report(dest)
            data=dest.joinpath("summary.json").read_bytes()
            import hashlib
            digest=hashlib.sha256(data).hexdigest()
            self.assertEqual(BlobStore(root/"cas").get(digest),data)
            publish_bytes(dest/"artifact-index.json",json.dumps({"schema":1,"summary_sha256":digest}).encode())
            self.assertEqual(read_published_report(dest),{"valid":True})


    def test_published_report_rejects_corrupt_cas(self):
        from orchestrator import read_published_report, publish_bytes
        from cas import BlobStore
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            dest=root/"plan-report"
            dest.mkdir()
            data=b'{"valid":true}'
            digest=BlobStore(root/"cas").put(data)
            publish_bytes(dest/"summary.json",data)
            publish_bytes(dest/"artifact-index.json",json.dumps({"schema":1,"summary_sha256":digest}).encode())
            (root/"cas"/digest).write_bytes(b"corrupt")
            with self.assertRaisesRegex(ValueError,"corrupt blob"):
                read_published_report(dest)


    def test_restore_report_index_requires_trusted_digest(self):
        from orchestrator import restore_report_index, publish_bytes
        from cas import BlobStore
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            dest=root/"plan-report"
            dest.mkdir()
            store=BlobStore(root/"cas")
            data=b'{"valid":true}'
            digest=store.put(data)
            other=store.put(b'{"valid":false}')
            publish_bytes(dest/"summary.json",data)
            with self.assertRaisesRegex(ValueError,"trusted digest"):
                restore_report_index(dest,other)
            self.assertFalse((dest/"artifact-index.json").exists())
            self.assertEqual(restore_report_index(dest,digest),{"valid":True})
            self.assertEqual(restore_report_index(dest,digest),{"valid":True})
            publish_bytes(dest/"artifact-index.json",json.dumps({"schema":1,"summary_sha256":other}).encode())
            with self.assertRaisesRegex(ValueError,"existing index conflicts"):
                restore_report_index(dest,digest)


    def test_restore_report_index_rejects_corrupt_blob_and_active_writer(self):
        from orchestrator import restore_report_index, publish_bytes
        from execution_lock import execution_lock
        from cas import BlobStore
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            dest=root/"plan-report"
            dest.mkdir()
            data=b'{"valid":true}'
            digest=BlobStore(root/"cas").put(data)
            publish_bytes(dest/"summary.json",data)
            with execution_lock(dest/".resume.lock"):
                with self.assertRaises(OSError):
                    restore_report_index(dest,digest)
            (root/"cas"/digest).write_bytes(b"corrupt")
            with self.assertRaisesRegex(ValueError,"corrupt blob"):
                restore_report_index(dest,digest)
            self.assertFalse((dest/"artifact-index.json").exists())

    def test_recovery_rejects_missing_successful_dependency(self):
        from execution_recovery import recover
        from execution_journal import identity, append
        from recovery_artifacts import manifest
        plan={"tasks":[{"id":"a","depends_on":[]},{"id":"b","depends_on":["a"]}]}
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            task=root/"task-62"
            task.mkdir()
            (task/"result").write_text("ok")
            journal=root/"execution-transactions.jsonl"
            append(journal,identity(plan,"rev"))
            append(journal,{"task":"b","result":{"status":"passed","exit_code":0},"files":manifest(task)})
            with self.assertRaisesRegex(ValueError,"recovered dependency missing"):
                recover(root,plan,"rev")

    def test_recovery_rejects_linked_transaction_journal(self):
        from execution_recovery import recover
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            with patch.object(type(root),"is_symlink",return_value=True):
                with self.assertRaisesRegex(ValueError,"journal must not be a link"):
                    recover(root,{"tasks":[]},"rev")

    def test_recovery_rejects_linked_legacy_journals(self):
        from execution_recovery import recover
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            for name in ("execution-results.jsonl","execution-evidence.jsonl"):
                with self.subTest(name=name):
                    with patch.object(type(root),"is_symlink",lambda path: path.name==name):
                        with self.assertRaisesRegex(ValueError,"legacy journal must not be a link"):
                            recover(root,{"tasks":[]},"rev")

    def test_report_read_and_repair_reject_linked_files(self):
        from orchestrator import read_published_report, restore_report_index
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            for name in ("summary.json","artifact-index.json"):
                with self.subTest(name=name):
                    with patch.object(type(root),"is_symlink",lambda path: path.name==name):
                        with self.assertRaisesRegex(ValueError,"report files must not be links"):
                            read_published_report(root)
                        with self.assertRaisesRegex(ValueError,"report files must not be links"):
                            restore_report_index(root,"0"*64)

    def test_artifact_mutation_during_hash_is_rejected(self):
        from recovery_artifacts import manifest
        from unittest.mock import patch
        import hashlib
        original=hashlib.file_digest
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            artifact=root/"result"
            artifact.write_bytes(b"before")
            def mutate(stream, algorithm):
                digest=original(stream,algorithm)
                with artifact.open("ab") as writer:
                    writer.write(b"changed")
                return digest
            with patch("recovery_artifacts.hashlib.file_digest",side_effect=mutate):
                with self.assertRaisesRegex(ValueError,"artifact changed during hashing"):
                    manifest(root)

    def test_failed_atomic_replace_preserves_previous_report(self):
        from orchestrator import publish_bytes
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            target=root/"summary.json"
            target.write_bytes(b"previous")
            with patch("orchestrator.os.replace",side_effect=OSError("injected replace failure")):
                with self.assertRaisesRegex(OSError,"injected replace failure"):
                    publish_bytes(target,b"next")
            self.assertEqual(target.read_bytes(),b"previous")
            self.assertEqual(list(root.glob(".publish-*")),[])

    def test_failed_file_sync_preserves_previous_report(self):
        from orchestrator import publish_bytes
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            target=root/"summary.json"
            target.write_bytes(b"previous")
            with patch("orchestrator.os.fsync",side_effect=OSError("injected sync failure")):
                with self.assertRaisesRegex(OSError,"injected sync failure"):
                    publish_bytes(target,b"next")
            self.assertEqual(target.read_bytes(),b"previous")
            self.assertEqual(list(root.glob(".publish-*")),[])

    def test_directory_sync_failure_leaves_replaced_report(self):
        from orchestrator import publish_bytes
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            target=root/"summary.json"
            target.write_bytes(b"previous")
            with patch("orchestrator.sync_directory",side_effect=OSError("directory sync failed")):
                with self.assertRaisesRegex(OSError,"directory sync failed"):
                    publish_bytes(target,b"next")
            self.assertEqual(target.read_bytes(),b"next")
            self.assertEqual(list(root.glob(".publish-*")),[])

    def test_process_exit_before_replace_preserves_report(self):
        import sys
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            target=root/"summary.json"
            target.write_bytes(b"previous")
            code="import os,sys; from pathlib import Path; import orchestrator; orchestrator.os.replace=lambda *args: os._exit(73); orchestrator.publish_bytes(Path(sys.argv[1]),b'next')"
            child=subprocess.run([sys.executable,"-c",code,str(target)],cwd=Path(__file__).resolve().parent,timeout=20)
            self.assertEqual(child.returncode,73)
            self.assertEqual(target.read_bytes(),b"previous")

    def test_process_exit_after_replace_exposes_complete_report(self):
        import sys
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            target=root/"summary.json"
            target.write_bytes(b"previous")
            code="import os,sys; from pathlib import Path; import orchestrator; orchestrator.sync_directory=lambda *args: os._exit(74); orchestrator.publish_bytes(Path(sys.argv[1]),b'next')"
            child=subprocess.run([sys.executable,"-c",code,str(target)],cwd=Path(__file__).resolve().parent,timeout=20)
            self.assertEqual(child.returncode,74)
            self.assertEqual(target.read_bytes(),b"next")

    def test_process_exit_with_torn_transaction_rejects_recovery(self):
        import sys
        from execution_journal import identity, append
        from execution_recovery import recover
        plan={"tasks":[]}
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            journal=root/"execution-transactions.jsonl"
            append(journal,identity(plan,"rev"))
            code="import os,sys; f=open(sys.argv[1],'ab'); f.write(b'{'); f.flush(); os.fsync(f.fileno()); os._exit(75)"
            child=subprocess.run([sys.executable,"-c",code,str(journal)],timeout=20)
            self.assertEqual(child.returncode,75)
            with self.assertRaisesRegex(ValueError,"incomplete transaction journal"):
                recover(root,plan,"rev")

    def test_artifact_directory_mutation_during_hash_is_rejected(self):
        from recovery_artifacts import manifest
        import hashlib
        original=hashlib.file_digest
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            (root/"result").write_bytes(b"ok")
            def mutate(stream, algorithm):
                digest=original(stream,algorithm)
                (root/"unexpected").write_bytes(b"new")
                return digest
            with patch("recovery_artifacts.hashlib.file_digest",side_effect=mutate):
                with self.assertRaisesRegex(ValueError,"artifact directory changed"):
                    manifest(root)

    def test_complete_transaction_survives_process_exit(self):
        import sys
        from execution_journal import identity, append
        from execution_recovery import recover
        from recovery_artifacts import manifest
        plan={"tasks":[{"id":"a","depends_on":[]},{"id":"b","depends_on":["a"]}]}
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            task=root/"task-61"
            task.mkdir()
            (task/"result").write_bytes(b"ok")
            journal=root/"execution-transactions.jsonl"
            append(journal,identity(plan,"rev"))
            row={"task":"a","result":{"status":"passed","exit_code":0},"files":manifest(task)}
            code="import os,sys,json; from pathlib import Path; from execution_journal import append; append(Path(sys.argv[1]),json.loads(sys.argv[2])); os._exit(76)"
            child=subprocess.run([sys.executable,"-c",code,str(journal),json.dumps(row)],cwd=Path(__file__).resolve().parent,timeout=20)
            self.assertEqual(child.returncode,76)
            results,evidence=recover(root,plan,"rev")
            self.assertEqual(results,{"a":row["result"]})
            self.assertEqual(evidence,{"a":row["files"]})

    def test_real_gateway_executor_resume_after_process_exit(self):
        import shutil
        if shutil.which("node") is None:
            self.fail("node required for real executor regression")
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            target=root/"apps/web-lite/gateway/gateway.test.mjs"
            target.parent.mkdir(parents=True)
            target.write_text("import test from 'node:test'; test('smoke',()=>{});",encoding="utf-8")
            subprocess.check_call(["git","-C",str(root),"init"])
            subprocess.check_call(["git","-C",str(root),"add","."])
            subprocess.check_call(["git","-C",str(root),"-c","user.name=Test","-c","user.email=test@example.invalid","commit","-m","fixture"])
            request={"schema":1,"task":"web-gateway-tests","runs":1,"timeout_seconds":30}
            plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":request},{"id":"b","depends_on":["a"],"request":request}]}
            output=Path(d)/"output"
            import sys
            script = """
import os,sys,json
from pathlib import Path
from unittest.mock import patch
import orchestrator
from scheduler import execute
def interrupted(plan,worker,workers,**kwargs):
    def record(key,row):
        kwargs["on_result"](key,row)
        os._exit(77 if row["status"]=="passed" else 78)
    return execute(plan,worker,workers,on_result=record)
with patch("orchestrator.execute",side_effect=interrupted):
    orchestrator.run(json.loads(sys.argv[3]),Path(sys.argv[1]),Path(sys.argv[2]),workers=1)
"""
            child=subprocess.run([sys.executable,"-c",script,str(root),str(output),json.dumps(plan)],
                                 cwd=Path(__file__).resolve().parent,capture_output=True,timeout=90)
            self.assertEqual(child.returncode,77,child.stderr)
            source=next(output.glob("plan-*"))
            with self.assertRaisesRegex(ValueError,"configuration mismatch"):
                run(plan,root,output,workers=2,resume=source)
            result,dest=run(plan,root,output,workers=1,resume=source)
            self.assertTrue(result["valid"])
            self.assertFalse((source/"task-62").exists())
            self.assertTrue((dest/"task-62"/"results").is_dir())
