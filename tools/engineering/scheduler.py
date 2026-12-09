"""Execute validated plans through a trusted worker callback."""
from concurrent.futures import ThreadPoolExecutor, as_completed
from task_dag import layers

def execute(plan, worker, max_workers=2):
    order=layers(plan)
    if type(max_workers) is not int or not 1<=max_workers<=8:
        raise ValueError("invalid worker limit")
    nodes={row["id"]:row for row in plan["tasks"]}
    results={}
    with ThreadPoolExecutor(max_workers=max_workers) as pool:
        for group in order:
            pending={}
            for key in group:
                row=nodes[key]
                if any(results[d]["status"]!="passed" for d in row["depends_on"]):
                    results[key]={"status":"blocked"}
                    continue
                pending[pool.submit(worker,key,row["request"])]=key
            for future in as_completed(pending):
                key=pending[future]
                try:
                    code=future.result()
                    results[key]={"status":"passed" if type(code) is int and code==0 else "failed",
                                  "exit_code":code if type(code) is int else None}
                except Exception as exc:
                    results[key]={"status":"error","error_type":type(exc).__name__}
    return {"schema":1,"valid":all(r["status"]=="passed" for r in results.values()),
            "tasks":{k:results[k] for k in sorted(results)}}
