import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import isolated_executor

class IsolatedExecutorTests(unittest.TestCase):
    def test_provenance_and_cleanup(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)/"repo"
            root.mkdir()
            output=Path(d)/"output"
            task=Path(d)/"task.json"
            task.write_text("{}")
            def git(*args):
                return subprocess.check_output(["git","-C",str(root),*args],text=True).strip()
            git("init")
            git("-c","user.name=Test","-c","user.email=test@example.invalid","commit","--allow-empty","-m","initial")
            commit=git("rev-parse","HEAD")
            original=subprocess.run
            seen=[]
            def run(args,*a,**kw):
                if len(args)>1 and str(args[1]).endswith("executor.py"):
                    checkout=Path(kw["cwd"])
                    seen.append(checkout)
                    self.assertNotEqual(checkout,root)
                    dest=Path(args[-1])
                    self.assertEqual(json.loads((dest/"snapshot.json").read_text())["manifest"]["commit"],commit)
                    return subprocess.CompletedProcess(args,1)
                return original(args,*a,**kw)
            old=Path.cwd()
            try:
                os.chdir(root)
                with patch.object(sys,"argv",["isolated_executor",str(task),"--output",str(output)]), patch("isolated_executor.subprocess.run",side_effect=run), patch("environment_fingerprint.version",return_value="test"):
                    self.assertEqual(isolated_executor.main(),1)
                    self.assertEqual(isolated_executor.main(),1)
            finally:
                os.chdir(old)
            self.assertEqual(len(list(output.iterdir())),2)
            self.assertEqual(len(seen),2)
            self.assertTrue(all(not p.exists() for p in seen))
            self.assertEqual(git("status","--porcelain"),"")
