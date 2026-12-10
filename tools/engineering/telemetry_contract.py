"""Versioned, content-free telemetry records."""
import re

def validate(record):
    required = {"schema","task_id","trace_id","span_id","attempt","commit","target","operation","duration_ms","status","tokens","parent_span_id","model"}
    if not isinstance(record, dict) or set(record) != required:
        raise ValueError("invalid record fields")
    if type(record["schema"]) is not int or record["schema"] != 1:
        raise ValueError("unsupported schema")
    for name in ("task_id","trace_id","span_id","operation"):
        if not isinstance(record[name], str) or not re.fullmatch(r"[A-Za-z0-9_.-]{1,128}",record[name]):
            raise ValueError("invalid identifier")
    if not isinstance(record["commit"],str) or not re.fullmatch(r"[0-9a-f]{40}",record["commit"]):
        raise ValueError("invalid commit")
    for name in ("parent_span_id","model"):
        v = record[name]
        if v is not None and (not isinstance(v,str) or not re.fullmatch(r"[A-Za-z0-9_.-]{1,128}" if name == "parent_span_id" else r"[A-Za-z0-9_./:-]{1,128}",v)):
            raise ValueError("invalid optional identity")
    if record["parent_span_id"] == record["span_id"]:
        raise ValueError("self parent")
    if record["target"] not in ("cloud","local","ci"):
        raise ValueError("invalid target")
    if record["status"] not in ("success","failure","cancelled"):
        raise ValueError("invalid status")
    for name, minimum in (("attempt",1),("duration_ms",0)):
        if type(record[name]) is not int or record[name] < minimum:
            raise ValueError("invalid counter")
    t = record["tokens"]
    if not isinstance(t,dict) or set(t) != {"input","output","cached_input","reasoning","source"}:
        raise ValueError("invalid token fields")
    if t["source"] not in ("provider_usage","estimate","unavailable"):
        raise ValueError("invalid measurement source")
    for name in ("input","output","cached_input","reasoning"):
        v = t[name]
        if v is not None and (type(v) is not int or v < 0 or t["source"] == "unavailable"):
            raise ValueError("invalid token counter")
    for part,total in (("cached_input","input"),("reasoning","output")):
        if t[part] is not None and (t[total] is None or t[part] > t[total]):
            raise ValueError("invalid token subset")
    return record

def total_tokens(record):
    t = validate(record)["tokens"]
    return None if t["input"] is None or t["output"] is None else t["input"] + t["output"]
