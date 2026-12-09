"""Validate trusted local execution plans before starting any tasks."""
import re
from executor import validate

def layers(plan):
    if not isinstance(plan,dict) or set(plan)!={"schema","tasks"} or type(plan["schema"]) is not int or plan["schema"]!=1:
        raise ValueError("invalid plan")
    tasks=plan["tasks"]
    if not isinstance(tasks,list) or not 1<=len(tasks)<=100:
        raise ValueError("invalid task count")
    graph={}
    for row in tasks:
        if not isinstance(row,dict) or set(row)!={"id","depends_on","request"}:
            raise ValueError("invalid node")
        key=row["id"]
        if not isinstance(key,str) or not re.fullmatch(r"[a-zA-Z0-9_-]{1,64}",key) or key in graph:
            raise ValueError("invalid or duplicate node id")
        deps=row["depends_on"]
        if not isinstance(deps,list) or any(not isinstance(d,str) for d in deps) or len(set(deps))!=len(deps):
            raise ValueError("invalid dependencies")
        validate(row["request"])
        graph[key]=set(deps)
    if any(not deps<=graph.keys() for deps in graph.values()):
        raise ValueError("unknown dependency")
    done=set()
    result=[]
    while len(done)<len(graph):
        ready=sorted(k for k,deps in graph.items() if k not in done and deps<=done)
        if not ready:
            raise ValueError("dependency cycle")
        result.append(ready)
        done.update(ready)
    return result
