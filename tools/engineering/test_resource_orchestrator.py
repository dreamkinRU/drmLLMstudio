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
