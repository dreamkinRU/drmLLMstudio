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
            evidence=[json.loads(line) for line in (dest/"execution-evidence.jsonl").read_text().splitlines()]
            self.assertEqual({row["task"] for row in evidence[1:]},{"A","a"})
            self.assertTrue(all("request.json" in row["files"] for row in evidence[1:]))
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
                result,dest=run(plan,root,output,workers=1,resume=source)
            self.assertTrue(result["valid"])
            self.assertEqual(launched,["task-61","task-62"])
            self.assertNotEqual(source,dest)
            self.assertFalse((source/"task-62").exists())
            self.assertTrue((dest/"task-61"/"request.json").is_file())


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
            (source/"task-61").mkdir()
            with self.assertRaisesRegex(ValueError,"uncertain prior task"):
                run(plan,root,output,resume=source)
            self.assertEqual(list(output.glob("plan-*")),[source])
