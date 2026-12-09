"""Local operator approval boundary; never accepts commands or paths from MCP."""
import hashlib
import json
import threading
from task_dag import layers

def identity(plan):
    layers(plan)
    return hashlib.sha256(json.dumps(plan,sort_keys=True,separators=(",",":"),allow_nan=False).encode()).hexdigest()

class Approval:
    def __init__(self,plan,runner):
        self._digest=identity(plan)
        self._runner=runner
        self._lock=threading.Lock()
        self._used=False
    def execute(self,plan):
        # Copy before validation to avoid caller mutation after approval.
        plan=json.loads(json.dumps(plan,allow_nan=False))
        with self._lock:
            if self._used or identity(plan)!=self._digest:
                raise PermissionError("plan not approved or approval consumed")
            self._used=True
        return self._runner(plan)
