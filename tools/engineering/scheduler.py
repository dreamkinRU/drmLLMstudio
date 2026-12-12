"""Execute validated plans through a trusted worker callback."""
from concurrent.futures import ThreadPoolExecutor, wait, FIRST_COMPLETED
from task_dag import layers
from execution_journal import validate_result

def execute(plan, worker, max_workers=2, *, on_result=None, recovered=None, verify_recovered=None, cancel=None):
    layers(plan)
    if type(max_workers) is not int or not 1<=max_workers<=8:
        raise ValueError("invalid worker limit")
    nodes={row["id"]:row for row in plan["tasks"]}
    results={}
    if recovered is not None:
        if not isinstance(recovered,dict) or not set(recovered)<=set(nodes) or not callable(verify_recovered):
            raise ValueError("invalid recovery input")
        for key,row in recovered.items():
            validate_result(row)
            if row["status"]!="passed":
                raise ValueError("only verified successful tasks can be recovered")
            if not all(d in recovered for d in nodes[key]["depends_on"]):
                raise ValueError("recovered dependency missing")
        for key in sorted(recovered):
            if verify_recovered(key,nodes[key]["request"],dict(recovered[key])) is not True:
                raise ValueError("recovered result not verified")
            results[key]=dict(recovered[key])
    remaining=set(nodes)-set(results)
    def record(key, result):
        if on_result is not None:
            on_result(key, dict(result))
        results[key]=result
    skipped=object()
    def guarded_worker(key,request):
        if cancel is not None and cancel.is_set():
            return skipped
        return worker(key,request)
    pending={}
    with ThreadPoolExecutor(max_workers=max_workers) as pool:
        while remaining or pending:
            for key in sorted(remaining):
                if cancel is not None and cancel.is_set():
                    record(key, {"status":"cancelled"})
                    remaining.remove(key)
                    continue
                row=nodes[key]
                deps=row["depends_on"]
                if not all(d in results for d in deps):
                    continue
                if any(results[d]["status"]!="passed" for d in deps):
                    record(key, {"status":"blocked"})
                    remaining.remove(key)
                elif len(pending)<max_workers:
                    pending[pool.submit(guarded_worker,key,row["request"])]=key
                    remaining.remove(key)
            if not pending:
                continue
            done,_=wait(pending,return_when=FIRST_COMPLETED)
            for future in done:
                key=pending.pop(future)
                try:
                    code=future.result()
                    result={"status":"cancelled"} if code is skipped else {"status":"passed" if type(code) is int and code==0 else "failed",
                            "exit_code":code if type(code) is int else None}
                except Exception as exc:
                    result={"status":"error","error_type":type(exc).__name__}
                record(key, result)
    return {"schema":1,"valid":all(r["status"]=="passed" for r in results.values()),
            "tasks":{k:results[k] for k in sorted(results)}}
