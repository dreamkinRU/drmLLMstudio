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
