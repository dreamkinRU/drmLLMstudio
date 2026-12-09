import json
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

if __name__=="__main__":
    main()
