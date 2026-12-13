import json
import os
import sys
import threading
from resource_policy import Policy
from pathlib import Path
import tempfile
from cas import BlobStore
from orchestrator import run

def main():
    request={"schema":1,"task":"web-gateway-tests","runs":1,"timeout_seconds":180}
    plan={"schema":1,"tasks":[{"id":"gateway","depends_on":[],"request":request}]}
    with tempfile.TemporaryDirectory() as d:
        output=Path(d)
        result,dest=run(plan,Path.cwd(),output,1)
        index=json.loads((dest/"artifact-index.json").read_text())
        if BlobStore(output/"cas").get(index["summary_sha256"])!=(dest/"summary.json").read_bytes():
            raise RuntimeError("CAS mismatch")
        if not result["valid"]:
            for log in dest.rglob("*.log"):
                print(log.read_text(errors="replace")[-8000:])
            raise RuntimeError("workload failed")
        print(json.dumps(result))
        parent=os.environ.get("DRM_TEST_CGROUP_PARENT")
        if sys.platform=="win32" or (sys.platform=="linux" and parent):
            policy=Policy(2*1024**3,75,64,240)
            result,dest=run(plan,Path.cwd(),output,1,policy=policy,cgroup_parent=parent)
            outcomes=list(dest.rglob("resource-outcome.json"))
            if not result["valid"] or len(outcomes)!=1 or json.loads(outcomes[0].read_text())["status"]!="passed":
                for log in dest.rglob("*.log"):
                    print(log.read_text(errors="replace")[-8000:])
                raise RuntimeError("bounded workload failed")
            if not (outcomes[0].parent/"executor.log").is_file():
                raise RuntimeError("missing bounded log")
            event=threading.Event()
            event.set()
            result,dest=run(plan,Path.cwd(),output,1,policy=policy,cancel=event,cgroup_parent=parent)
            outcomes=list(dest.rglob("resource-outcome.json"))
            if result["valid"] or result["tasks"]["gateway"]!={"status":"cancelled"} or outcomes or list(dest.glob("task-*")):
                raise RuntimeError("cancelled workload was not rejected")

if __name__=="__main__":
    main()
