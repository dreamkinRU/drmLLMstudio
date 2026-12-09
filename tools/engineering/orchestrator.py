"""Trusted local orchestrator; no remote requests or arbitrary commands."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from scheduler import execute
from cas import BlobStore
from task_dag import layers

def run(plan, repo, output, workers=2):
    layers(plan)
    if type(workers) is not int or not 1<=workers<=8:
        raise ValueError("invalid worker limit")
    repo=Path(repo).resolve()
    output=Path(output).resolve()
    root=Path(subprocess.check_output(["git","-C",str(repo),"rev-parse","--show-toplevel"],text=True).strip()).resolve()
    if output.is_relative_to(root):
        raise ValueError("output must be outside repository")
    commit=subprocess.check_output(["git","-C",str(root),"rev-parse","HEAD"],text=True).strip()
    output.mkdir(parents=True,exist_ok=True)
    dest=Path(tempfile.mkdtemp(prefix="plan-",dir=output))
    script=Path(__file__).with_name("isolated_executor.py").resolve()
    def worker(key,request):
        # Prefix avoids Windows reserved device names in user-provided IDs.
        taskdir=dest/("task-"+key.encode("ascii").hex())
        taskdir.mkdir()
        request_path=taskdir/"request.json"
        request_path.write_text(json.dumps(request),encoding="utf-8")
        with (taskdir/"executor.log").open("wb") as log:
            return subprocess.run([sys.executable,str(script),str(request_path),
                                   "--output",str(taskdir/"results"),"--revision",commit],
                                  cwd=root,stdout=log,stderr=subprocess.STDOUT).returncode
    result=execute(plan,worker,workers)
    result["commit"]=commit
    data=json.dumps(result,indent=2).encode("utf-8")
    (dest/"summary.json").write_bytes(data)
    digest=BlobStore(output/"cas").put(data)
    (dest/"artifact-index.json").write_text(json.dumps({"schema":1,"summary_sha256":digest}),encoding="utf-8")
    return result,dest

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("plan",type=Path)
    p.add_argument("--output",type=Path,required=True)
    p.add_argument("--workers",type=int,default=2)
    a=p.parse_args()
    with a.plan.open("rb") as stream:
        raw=stream.read(262145)
    if len(raw)>262144:
        p.error("plan too large")
    result,dest=run(json.loads(raw),Path.cwd(),a.output,a.workers)
    print(json.dumps({"valid":result["valid"],"output":str(dest)}))
    return 0 if result["valid"] else 1

if __name__=="__main__":
    raise SystemExit(main())
