"""Bound execution journals to their original plan and revision."""
import hashlib
import json
import os

def identity(plan, revision):
    raw=json.dumps(plan,sort_keys=True,separators=(",",":"),allow_nan=False).encode("utf-8")
    return {"schema":1,"revision":revision,"plan_sha256":hashlib.sha256(raw).hexdigest()}

def append(path, row):
    with path.open("ab") as stream:
        stream.write(json.dumps(row,sort_keys=True,allow_nan=False).encode("utf-8")+b"\n")
        stream.flush()
        os.fsync(stream.fileno())

def validate_result(result):
    if not isinstance(result,dict):
        raise ValueError("invalid journal result")
    status=result.get("status")
    if status=="passed":
        valid=set(result)=={"status","exit_code"} and type(result["exit_code"]) is int and result["exit_code"]==0
    elif status=="failed":
        valid=set(result)=={"status","exit_code"} and (result["exit_code"] is None or (type(result["exit_code"]) is int and result["exit_code"]!=0))
    elif status in ("blocked","cancelled"):
        valid=set(result)=={"status"}
    elif status=="error":
        valid=set(result)=={"status","error_type"} and isinstance(result["error_type"],str) and bool(result["error_type"])
    else:
        valid=False
    if not valid:
        raise ValueError("invalid journal result")

def read(path, plan, revision):
    raw=path.read_bytes()
    lines=raw.split(b"\n")
    # Only newline-terminated records were fully framed.
    rows=[json.loads(line) for line in lines[:-1]]
    if not rows or rows[0]!=identity(plan,revision):
        raise ValueError("execution journal identity mismatch")
    keys={row["id"] for row in plan["tasks"]}
    results={}
    for row in rows[1:]:
        if not isinstance(row,dict) or set(row)!={"task","result"}:
            raise ValueError("invalid journal record")
        key=row["task"]
        result=row["result"]
        if not isinstance(key,str) or key not in keys or key in results:
            raise ValueError("invalid journal result")
        validate_result(result)
        results[key]=result
    return results, bool(lines[-1])
