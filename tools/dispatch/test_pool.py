import concurrent.futures
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

import pool


def example():
    plan = {"wave":"w1-1", "base":"1"*40, "cards":[
        dict(id=f"D1-{i:02}",files=[f"src/{i}.ts"],goal="extract",tests=["verify"],accept="checked")
        for i in range(10)]}
    return plan, {"wave":"w1-1","slots":{c["id"]:pool.blank() for c in plan["cards"]}}


class TestPool(unittest.TestCase):
    def test_published_manifest(self):
        root=Path(__file__).parent
        plan=json.loads((root/"wave.json").read_text(encoding="utf-8"))
        state=json.loads((root/"state.json").read_text(encoding="utf-8"))
        pool.validate(plan,state)
        self.assertEqual(len(plan["cards"]),10)

    def test_direction(self):
        plan,state=example()
        plan["cards"][-1]["id"]="D3-01"
        state["slots"]["D3-01"]=state["slots"].pop("D1-09")
        k,s=pool.transition(plan,state,"session-0001","claim",direction="D3")
        self.assertEqual(k,"D3-01")
        with self.assertRaises(ValueError):
            pool.transition(plan,s,"session-0002","claim",direction="D3")

    def test_profile(self):
        plan,state=example()
        plan["cards"][4]["profile"]="React"
        k,s=pool.transition(plan,state,"session-0001","claim",profile="React")
        self.assertEqual(k,"D1-04")
        with self.assertRaises(ValueError):
            pool.transition(plan,s,"session-0002","claim",profile="React")

    def test_duplicates(self):
        plan,state=example()
        key,held=pool.transition(plan,state,"session-0001","claim")
        self.assertEqual(pool.transition(plan,held,"session-0001","claim"),(key,held))
        with self.assertRaises(ValueError):
            pool.transition(plan,held,"session-0002","claim",key)
        with self.assertRaises(ValueError):
            pool.transition(plan,held,"session-0001","claim","D1-02")
        with self.assertRaises(ValueError):
            pool.transition(plan,held,"session-0002","review",key,"a"*40,"ok")

    def test_scope(self):
        plan,state=example()
        for bad in ["src/0.ts","SRC/0.ts","src/0.ts/foo","../x","/src","src/*"]:
            plan["cards"][1]["files"]=[bad]
            with self.assertRaises(ValueError):
                pool.validate(plan,state)
        for paths in [[], ["src/0.ts","main.tsx"]]:
            with self.assertRaises(ValueError):
                pool.check_diff(plan["cards"][0],paths)

    def test_handoff(self):
        plan,state=example()
        k,s=pool.transition(plan,state,"session-0001","claim")
        for action,sha,msg in [("review","","ok"),("review","1"*40,"ok"),("blocked","",""),("done","","x")]:
            with self.assertRaises(ValueError):
                pool.transition(plan,s,"session-0001",action,k,sha,msg)
        for action,sha in [("review","2"*40),("blocked","")]:
            _,r=pool.transition(plan,s,"session-0001",action,k,sha,"proof")
            self.assertEqual(r["slots"][k]["status"],action.upper())
            with self.assertRaises(ValueError):
                pool.transition(plan,r,"session-0001","review",k,"a"*40,"retry")

    def test_ten_concurrent_clients(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            def run(d,*args):
                return subprocess.check_output(args,cwd=d,stderr=subprocess.PIPE,text=True)
            def config(d):
                run(d,"git","config","user.email","dispatch@example.invalid")
                run(d,"git","config","user.name","dispatch-test")
            remote=root/"remote.git"
            run(root,"git","init","--bare","-q",str(remote))
            seed=root/"seed"
            run(root,"git","init","-q","-b",pool.QUEUE,str(seed))
            config(seed)
            tools=seed/"tools/dispatch"
            tools.mkdir(parents=True)
            shutil.copyfile(Path(pool.__file__),tools/"pool.py")
            plan,state=example()
            (seed/pool.STATE).write_text(json.dumps(state),encoding="utf-8")
            (seed/pool.MANIFEST).write_text(json.dumps(plan),encoding="utf-8")
            run(seed,"git","add",".")
            run(seed,"git","commit","-qm","seed")
            run(seed,"git","push","-q",str(remote),"HEAD:refs/heads/"+pool.QUEUE)
            def client(i):
                d=root/str(i)
                run(root,"git","clone","-q","-b",pool.QUEUE,str(remote),str(d))
                config(d)
                return json.loads(run(d,sys.executable,"tools/dispatch/pool.py","claim","--session",f"session-{i:04}"))[0]["id"]
            with concurrent.futures.ThreadPoolExecutor(10) as ex:
                ids=list(ex.map(client,range(10)))
            self.assertEqual(set(ids),set(state["slots"]))
            final=json.loads(run(remote,"git","show",pool.QUEUE+":"+pool.STATE))
            pool.validate(plan,final)
            self.assertEqual({s["session"] for s in final["slots"].values()},{f"session-{i:04}" for i in range(10)})
