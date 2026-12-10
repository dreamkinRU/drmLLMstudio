"""Reserve a task against a single shared queue and claims snapshot."""
import json
from resume_queue import decode_queue
from resume_select import select

def claim(backend, owner, verified):
    if not isinstance(owner,str) or not owner.strip():
        raise ValueError("owner required")
    raw, token = backend.read()
    data = json.loads(raw)
    if set(data) != {"version","tasks","claims"} or type(data["claims"]) is not dict:
        raise ValueError("invalid reservation snapshot")
    tasks = decode_queue(json.dumps({"version":data["version"],"tasks":data["tasks"]}))
    by_id = {str(t.id):t for t in tasks}
    claims = data["claims"]
    if any(k not in by_id or not isinstance(v,str) or not v.strip() for k,v in claims.items()):
        raise ValueError("invalid claim")
    existing = [by_id[k] for k,v in claims.items() if v == owner]
    if len(existing)>1:
        raise ValueError("ambiguous owner")
    if existing:
        return existing[0]
    chosen = select(tasks,[by_id[k] for k in claims],set(verified))
    if chosen is None:
        return None
    claims[str(chosen.id)] = owner
    backend.cas(token,json.dumps(data,sort_keys=True,separators=(",",":")).encode())
    return chosen
