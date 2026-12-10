"""Strict queue snapshot decoder; no implicit assignment from issue prose."""
import json
from resume_select import Task, valid_scope

def decode_queue(raw):
    def unique(pairs):
        out = {}
        for k,v in pairs:
            if k in out:
                raise ValueError("duplicate key")
            out[k]=v
        return out
    data=json.loads(raw,object_pairs_hook=unique)
    if not isinstance(data,dict) or set(data)!={"version","tasks"} or type(data["version"]) is not int or data["version"]!=1 or not isinstance(data["tasks"],list):
        raise ValueError("invalid queue")
    tasks=[]
    seen=set()
    for row in data["tasks"]:
        if not isinstance(row,dict) or set(row)!={"id","resources","dependencies"}:
            raise ValueError("invalid task")
        i=row["id"]
        if type(i) is not int or i<=0 or i in seen:
            raise ValueError("invalid task id")
        resources=row["resources"]
        deps=row["dependencies"]
        if not isinstance(resources,list) or not valid_scope(resources) or not isinstance(deps,list) or any(type(d) is not int or d<=0 or d==i for d in deps):
            raise ValueError("invalid task scope or dependencies")
        seen.add(i)
        tasks.append(Task(i,frozenset(resources),frozenset(deps)))
    return tuple(tasks)
