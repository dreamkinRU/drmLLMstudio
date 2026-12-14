"""Emit a stable decision event without raw remote responses or credentials."""
import json
from time import monotonic

def observed_cycle(run, emit, clock=monotonic):
    start = clock()
    try:
        result = run()
    except Exception as exc:
        emit(json.dumps({"schema":1,"event":"resume_cycle","status":"ERROR",
                         "error_type":type(exc).__name__,"elapsed_ms":max(0,round((clock()-start)*1000))}))
        raise
    emit(json.dumps({"schema":1,"event":"resume_cycle","status":result.status,
                     "next_task":result.next_task,"elapsed_ms":max(0,round((clock()-start)*1000))}))
    return result
