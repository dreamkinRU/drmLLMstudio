"""Trusted local orchestrator; no remote requests or arbitrary commands."""
import argparse
import hashlib
from dataclasses import asdict
import json
import os
import platform
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
from resource_policy import Policy
from worktrees import isolated_checkout
from snapshot_manifest import capture
from resource_controller import run as bounded_run
from scheduler import execute
from execution_journal import append, identity
from recovery_artifacts import manifest, verify
from execution_recovery import recover
from execution_lock import execution_lock
from cas import BlobStore
from task_dag import layers

def sync_directory(path):
    if os.name=="posix":
        fd=os.open(path,os.O_RDONLY|os.O_DIRECTORY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)

def publish_bytes(path,data):
    fd,name=tempfile.mkstemp(prefix=".publish-",dir=path.parent)
    try:
        with os.fdopen(fd,"wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name,path)
        sync_directory(path.parent)
    finally:
        Path(name).unlink(missing_ok=True)

def read_published_report(dest):
    dest=Path(dest)
    if any((dest/name).is_symlink() for name in ("artifact-index.json","summary.json")):
        raise ValueError("report files must not be links")
    index=json.loads((dest/"artifact-index.json").read_text(encoding="utf-8"))
    if not isinstance(index,dict) or set(index)!={"schema","summary_sha256"} or type(index["schema"]) is not int or index["schema"]!=1:
        raise ValueError("invalid artifact index")
    digest=index["summary_sha256"]
    data=BlobStore(dest.parent/"cas").get(digest)
    if (dest/"summary.json").read_bytes()!=data:
        raise ValueError("summary does not match committed artifact")
    return json.loads(data)

def restore_report_index(dest, expected_digest):
    """Repair a missing index using an independently trusted summary digest."""
    dest=Path(dest).resolve()
    with execution_lock(dest/".resume.lock"):
        if any((dest/name).is_symlink() for name in ("artifact-index.json","summary.json")):
            raise ValueError("report files must not be links")
        data=BlobStore(dest.parent/"cas").get(expected_digest)
        if (dest/"summary.json").read_bytes()!=data:
            raise ValueError("summary does not match trusted digest")
        result=json.loads(data)
        index=dest/"artifact-index.json"
        if index.exists():
            if json.loads(index.read_text(encoding="utf-8"))!={"schema":1,"summary_sha256":expected_digest}:
                raise ValueError("existing index conflicts with trusted digest")
        else:
            publish_bytes(index,json.dumps({"schema":1,"summary_sha256":expected_digest}).encode("utf-8"))
        return read_published_report(dest)

def sync_artifacts(root):
    # Flush file contents before committing their hashes to the journal.
    for path in root.rglob("*"):
        if path.is_file():
            with path.open("rb" if os.name=="posix" else "r+b") as stream:
                os.fsync(stream.fileno())
    for path in sorted((p for p in root.rglob("*") if p.is_dir()),key=lambda p:len(p.parts),reverse=True):
        sync_directory(path)
    sync_directory(root)
    sync_directory(root.parent)

def tool_identity(name):
    path=shutil.which(name)
    if path is None:
        return None
    with open(path,"rb") as stream:
        digest=hashlib.file_digest(stream,"sha256").hexdigest()
    return {"path":path,"sha256":digest}

def run(plan, repo, output, workers=2, policy=None, cancel=None, cgroup_parent=None, resume=None, *, expected_revision=None):
    if resume is None:
        return _run(plan,repo,output,workers,policy,cancel,cgroup_parent,resume,expected_revision=expected_revision)
    source=Path(resume).resolve()
    if source.parent!=Path(output).resolve() or not source.name.startswith("plan-") or not source.is_dir():
        raise ValueError("invalid resume source")
    with execution_lock(source/".resume.lock"):
        predecessor=source/"resume-predecessor"
        if predecessor.exists():
            name=predecessor.read_text(encoding="utf-8").strip()
            if not name.startswith("plan-") or Path(name).name!=name or name==source.name:
                raise ValueError("invalid resume predecessor")
            claim=source.parent/name/"resume-claimed"
            if not claim.is_file() or claim.read_text(encoding="utf-8").strip()!=source.name:
                raise ValueError("unclaimed resume successor")
        marker=source/"resume-claimed"
        if marker.exists():
            raise ValueError("resume source already claimed")
        return _run(plan,repo,output,workers,policy,cancel,cgroup_parent,resume,expected_revision=expected_revision)

def _run(plan, repo, output, workers=2, policy=None, cancel=None, cgroup_parent=None, resume=None, *, expected_revision=None):
    if policy is not None and not isinstance(policy,Policy):
        raise TypeError('invalid resource policy')
    cancel=threading.Event() if cancel is None else cancel
    layers(plan)
    if type(workers) is not int or not 1<=workers<=8:
        raise ValueError("invalid worker limit")
    repo=Path(repo).resolve()
    output=Path(output).resolve()
    configuration={"workers":workers,"policy":asdict(policy) if policy is not None else None,
                   "cgroup_parent":str(Path(cgroup_parent).resolve()) if cgroup_parent is not None else None,
                   "platform":sys.platform,"machine":platform.machine(),
                   "python":platform.python_version(),"node":tool_identity("node"),
                   "cargo":tool_identity("cargo")}
    if policy is not None:
        # Policy is a plan-wide workload budget, divided conservatively.
        if policy.cpu_percent<workers or policy.memory_bytes<workers or policy.max_processes<workers:
            raise ValueError("resource budget too small for worker count")
        policy=Policy(policy.memory_bytes//workers,policy.cpu_percent//workers,policy.max_processes//workers,policy.timeout_seconds)
    root=Path(subprocess.check_output(["git","-C",str(repo),"rev-parse","--show-toplevel"],text=True).strip()).resolve()
    if output.is_relative_to(root):
        raise ValueError("output must be outside repository")
    commit=subprocess.check_output(["git","-C",str(root),"rev-parse","HEAD"],text=True).strip()
    if expected_revision is not None and commit != expected_revision:
        raise ValueError("repository revision changed before execution")
    output.mkdir(parents=True,exist_ok=True)
    recovered={}
    evidence_old={}
    if resume is not None:
        source=Path(resume).resolve()
        if source.parent!=output or not source.name.startswith("plan-"):
            raise ValueError("resume source must be a previous execution in output")
        if json.loads((source/"execution-config.json").read_text(encoding="utf-8"))!=configuration:
            raise ValueError("execution configuration mismatch")
        recovered,evidence_old=recover(source,plan,commit)
        for row in plan["tasks"]:
            key=row["id"]
            if key not in recovered and (source/("task-"+key.encode("ascii").hex())).exists():
                raise ValueError("uncertain prior task requires review")
    dest=Path(tempfile.mkdtemp(prefix="plan-",dir=output))
    with execution_lock(dest/".resume.lock"):
        sync_directory(output)
        if resume is not None:
            with (dest/"resume-predecessor").open("x",encoding="utf-8") as stream:
                stream.write(source.name+"\n")
                stream.flush()
                os.fsync(stream.fileno())
            sync_directory(dest)
        with (dest/"execution-config.json").open("x",encoding="utf-8") as stream:
            json.dump(configuration,stream,sort_keys=True)
            stream.flush()
            os.fsync(stream.fileno())
        for key in recovered:
            name="task-"+key.encode("ascii").hex()
            shutil.copytree(source/name,dest/name)
            if not verify(dest/name,evidence_old[key]):
                raise ValueError("copied artifact verification failed")
        script=Path(__file__).with_name("isolated_executor.py").resolve()
        def worker(key,request):
            # Prefix avoids Windows reserved device names in user-provided IDs.
            taskdir=dest/("task-"+key.encode("ascii").hex())
            taskdir.mkdir()
            request_path=taskdir/"request.json"
            request_path.write_text(json.dumps(request),encoding="utf-8")
            if policy is not None:
                # The supervisor owns checkout lifetime, outside the killed job.
                with isolated_checkout(root,commit) as (checkout,actual):
                    provenance=capture(checkout)
                    if actual!=commit or provenance["manifest"]["commit"]!=commit:
                        raise RuntimeError("checkout commit mismatch")
                    results=taskdir/"results"
                    results.mkdir()
                    (results/"snapshot.json").write_text(json.dumps(provenance),encoding="utf-8")
                    command=[sys.executable,str(script.with_name("executor.py")),str(request_path),"--output",str(results)]
                    with (taskdir/"executor.log").open("wb") as log:
                        outcome=bounded_run(command,checkout,policy,cancel,cgroup_parent,stream=log)
                (taskdir/"resource-outcome.json").write_text(json.dumps(outcome),encoding="utf-8")
                return 0 if outcome["status"]=="passed" else 1
            with (taskdir/"executor.log").open("wb") as log:
                return subprocess.run([sys.executable,str(script),str(request_path),
                                       "--output",str(taskdir/"results"),"--revision",commit],
                                      cwd=root,stdout=log,stderr=subprocess.STDOUT).returncode
        # Each terminal result is durable before dependent work is released.
        transaction=dest/"execution-transactions.jsonl"
        append(transaction,identity(plan,commit))
        def record(key,row):
            files=None
            if row["status"]=="passed":
                taskdir=dest/("task-"+key.encode("ascii").hex())
                files=manifest(taskdir)
                sync_artifacts(taskdir)
                if not verify(taskdir,files):
                    raise ValueError("artifacts changed during synchronization")
            append(transaction,{"task":key,"result":row,"files":files})
        for key,row in recovered.items():
            record(key,row)
        sync_directory(dest)
        if resume is not None:
            # Prepare a recoverable successor before consuming the source.
            fd, temporary=tempfile.mkstemp(prefix=".claim-",dir=source)
            try:
                with os.fdopen(fd,"w",encoding="utf-8") as stream:
                    stream.write(dest.name+"\n")
                    stream.flush()
                    os.fsync(stream.fileno())
                os.replace(temporary,source/"resume-claimed")
            finally:
                Path(temporary).unlink(missing_ok=True)
            sync_directory(source)
        result=execute(plan,worker,workers,on_result=record,cancel=cancel,
                       recovered=recovered if resume is not None else None,
                       verify_recovered=lambda key,request,row: verify(
                           dest/("task-"+key.encode("ascii").hex()),evidence_old[key]))
        if policy is not None:
            for key,row in result["tasks"].items():
                outcome_path=dest/("task-"+key.encode("ascii").hex())/"resource-outcome.json"
                if outcome_path.is_file():
                    row["resource_outcome"]=json.loads(outcome_path.read_text(encoding="utf-8"))
        result["commit"]=commit
        data=json.dumps(result,indent=2).encode("utf-8")
        digest=BlobStore(output/"cas").put(data)
        publish_bytes(dest/"summary.json",data)
        publish_bytes(dest/"artifact-index.json",json.dumps({"schema":1,"summary_sha256":digest}).encode("utf-8"))
        if read_published_report(dest)!=result:
            raise ValueError("published report differs from execution result")
        return result,dest

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("plan",type=Path)
    p.add_argument("--output",type=Path,required=True)
    p.add_argument("--workers",type=int,default=2)
    p.add_argument("--resume",type=Path)
    p.add_argument("--resource-policy",type=Path)
    p.add_argument("--cgroup-parent",type=Path)
    a=p.parse_args()
    policy=None
    if a.resource_policy:
        with a.resource_policy.open("rb") as stream:
            raw_policy=stream.read(4097)
        if len(raw_policy)>4096:
            p.error("resource policy too large")
        try:
            policy=Policy(**json.loads(raw_policy))
        except (ValueError,TypeError) as exc:
            p.error(str(exc))
    elif a.cgroup_parent:
        p.error("--cgroup-parent requires --resource-policy")
    with a.plan.open("rb") as stream:
        raw=stream.read(262145)
    if len(raw)>262144:
        p.error("plan too large")
    import signal
    cancel=threading.Event()
    previous=signal.getsignal(signal.SIGINT)
    if policy is not None:
        signal.signal(signal.SIGINT,lambda *_: cancel.set())
    try:
        result,dest=run(json.loads(raw),Path.cwd(),a.output,a.workers,policy=policy,cgroup_parent=a.cgroup_parent,cancel=cancel,resume=a.resume)
    finally:
        if policy is not None:
            signal.signal(signal.SIGINT,previous)
    print(json.dumps({"valid":result["valid"],"output":str(dest)}))
    return 0 if result["valid"] else 1

if __name__=="__main__":
    raise SystemExit(main())
