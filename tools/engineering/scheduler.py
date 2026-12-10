"""Execute validated plans through a trusted worker callback."""
from concurrent.futures import ThreadPoolExecutor, wait, FIRST_COMPLETED
from task_dag import layers

def execute(plan, worker, max_workers=2):
    layers(plan)
    if type(max_workers) is not int or not 1<=max_workers<=8:
        raise ValueError("invalid worker limit")
    nodes={row["id"]:row for row in plan["tasks"]}
    remaining=set(nodes)
    results={}
    pending={}
    with ThreadPoolExecutor(max_workers=max_workers) as pool:
        while remaining or pending:
            for key in sorted(remaining):
                row=nodes[key]
                deps=row["depends_on"]
                if not all(d in results for d in deps):
                    continue
                if any(results[d]["status"]!="passed" for d in deps):
                    results[key]={"status":"blocked"}
                    remaining.remove(key)
                elif len(pending)<max_workers:
                    pending[pool.submit(worker,key,row["request"])]=key
                    remaining.remove(key)
            if not pending:
                continue
            done,_=wait(pending,return_when=FIRST_COMPLETED)
            for future in done:
                key=pending.pop(future)
                try:
                    code=future.result()
                    results[key]={"status":"passed" if type(code) is int and code==0 else "failed",
                                  "exit_code":code if type(code) is int else None}
                except Exception as exc:
                    results[key]={"status":"error","error_type":type(exc).__name__}
    return {"schema":1,"valid":all(r["status"]=="passed" for r in results.values()),
            "tasks":{k:results[k] for k in sorted(results)}}
