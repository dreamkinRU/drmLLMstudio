from collections import defaultdict
from telemetry_contract import validate,total_tokens

def summarize(records):
    groups=defaultdict(lambda: dict(spans=0,known_tokens=0,unknown_spans=0,span_ms=0))
    seen=set()
    for r in records:
        validate(r)
        key=(r["trace_id"],r["span_id"])
        if key in seen:
            raise ValueError("duplicate span")
        seen.add(key)
        g=groups[(r["task_id"],r["target"],r["tokens"]["source"])]
        g["spans"]+=1
        g["span_ms"]+=r["duration_ms"]
        n=total_tokens(r)
        if n is None:
            g["unknown_spans"]+=1
        else:
            g["known_tokens"]+=n
    return [dict(task_id=k[0],target=k[1],source=k[2],**v) for k,v in sorted(groups.items())]
