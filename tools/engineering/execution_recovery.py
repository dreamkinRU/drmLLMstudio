"""Read verified successful tasks from a previous trusted execution."""
import json
from execution_journal import identity, read, validate_result
from recovery_artifacts import verify

def recover(source,plan,revision):
    def check_dependencies(results):
        for node in plan["tasks"]:
            if node["id"] in results and not all(dep in results for dep in node.get("depends_on", [])):
                raise ValueError("recovered dependency missing")

    transaction=source/"execution-transactions.jsonl"
    if transaction.is_symlink():
        raise ValueError("transaction journal must not be a link")
    if transaction.exists():
        raw=transaction.read_bytes()
        if not raw.endswith(b"\n"):
            raise ValueError("incomplete transaction journal")
        rows=[json.loads(line) for line in raw.splitlines()]
        if not rows or rows[0]!=identity(plan,revision):
            raise ValueError("transaction identity mismatch")
        keys={row["id"] for row in plan["tasks"]}
        seen=set()
        results={}
        evidence={}
        for row in rows[1:]:
            if not isinstance(row,dict) or set(row)!={"task","result","files"}:
                raise ValueError("invalid transaction")
            key=row["task"]
            if not isinstance(key,str) or key not in keys or key in seen:
                raise ValueError("invalid transaction task")
            seen.add(key)
            validate_result(row["result"])
            if row["result"]["status"]=="passed":
                if not verify(source/("task-"+key.encode("ascii").hex()),row["files"]):
                    raise ValueError("artifact verification failed")
                results[key]=row["result"]
                evidence[key]=row["files"]
            elif row["files"] is not None:
                raise ValueError("unexpected transaction evidence")
        check_dependencies(results)
        return results,evidence
    result_path=source/"execution-results.jsonl"
    evidence_path=source/"execution-evidence.jsonl"
    if result_path.is_symlink() or evidence_path.is_symlink():
        raise ValueError("legacy journal must not be a link")
    results,torn=read(result_path,plan,revision)
    if torn:
        raise ValueError("incomplete result journal requires review")
    raw=evidence_path.read_bytes()
    if not raw.endswith(b"\n"):
        raise ValueError("incomplete evidence journal")
    rows=[json.loads(line) for line in raw.splitlines()]
    if not rows or rows[0]!=identity(plan,revision):
        raise ValueError("evidence identity mismatch")
    evidence={}
    keys={row["id"] for row in plan["tasks"]}
    for row in rows[1:]:
        if not isinstance(row,dict) or set(row)!={"task","files"} or not isinstance(row["task"],str) or row["task"] not in keys or row["task"] in evidence:
            raise ValueError("invalid evidence record")
        evidence[row["task"]]=row["files"]
    if set(evidence)!={k for k,v in results.items() if v["status"]=="passed"}:
        raise ValueError("evidence and results disagree")
    for key in evidence:
        if not verify(source/("task-"+key.encode("ascii").hex()),evidence[key]):
            raise ValueError("artifact verification failed")
    successful={key:results[key] for key in evidence}
    check_dependencies(successful)
    return successful,evidence
