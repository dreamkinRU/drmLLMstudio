from collections import defaultdict
from telemetry_contract import validate,total_tokens

def summarize(records):
    parents={}
    # Raw span totals are not wall time or deduplicated provider usage.
    groups=defaultdict(lambda: dict(spans=0,known_tokens=0,unknown_spans=0,span_ms=0,root_span_ms=0,nested_spans=0))
    for r in records:
        validate(r)
        key=(r["trace_id"],r["span_id"])
        if key in parents:
            raise ValueError("duplicate span")
        parents[key]=(r["trace_id"],r["parent_span_id"]) if r["parent_span_id"] is not None else None
        g=groups[(r["task_id"],r["target"],r["tokens"]["source"])]
        g["spans"]+=1
        g["span_ms"]+=r["duration_ms"]
        if parents[key] is None:
            g["root_span_ms"]+=r["duration_ms"]
        else:
            g["nested_spans"]+=1
        n=total_tokens(r)
        if n is None:
            g["unknown_spans"]+=1
        else:
            g["known_tokens"]+=n
    resolved=set()
    for key in parents:
        path=set()
        current=key
        while current in parents and current not in resolved:
            if current in path:
                raise ValueError("cyclic span ancestry")
            path.add(current)
            current=parents[current]
        resolved.update(path)
    return [dict(task_id=k[0],target=k[1],source=k[2],**v) for k,v in sorted(groups.items())]
