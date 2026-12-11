"""MCP bridge; execution is available only through a trusted host adapter."""
import json
import sys
import threading
import logging
from task_dag import layers
from process_supervisor import UncertainExecution

TOOL={"name":"validate_plan","description":"Validate a local engineering plan and return dependency layers without executing it.","inputSchema":{"type":"object","properties":{"plan":{"type":"object"}},"required":["plan"],"additionalProperties":False}}

EXECUTE_TOOL={"name":"execute_plan","description":"Execute a host-approved engineering plan once.","inputSchema":{"type":"object","properties":{"plan":{"type":"object"},"approval":{"type":"string"}},"required":["plan","approval"],"additionalProperties":False}}

def bounded_executor(repo, output, policy, workers=2, cgroup_parent=None, *, isolated=False):
    """Build a trusted host adapter; never take resource settings from MCP."""
    from resource_policy import Policy
    from orchestrator import run
    if not isinstance(policy, Policy):
        raise TypeError("bounded execution requires resource policy")

    def execute(plan, cancel):
        if cancel.is_set():
            return {"valid":False,"status":"cancelled"}
        if isolated:
            from process_supervisor import supervise, run_pinned_plan
            import subprocess
            revision = subprocess.check_output(['git', '-C', str(repo), 'rev-parse', 'HEAD'], text=True, timeout=10).strip()
            from supervisor_guard import guarded_execute
            def launch(execution_id):
                from pathlib import Path
                execution_output = Path(output) / ("execution-" + execution_id)
                execution_output.mkdir(exist_ok=False)
                import sys
                if sys.platform == "linux":
                    from supervisor_cgroup import execution_scope
                    with execution_scope(cgroup_parent, execution_id) as group:
                        return supervise(run_pinned_plan, (repo, execution_output, policy, workers, group, plan, revision), cancel)
                return supervise(run_pinned_plan, (repo, execution_output, policy, workers, cgroup_parent, plan, revision), cancel)
            def verified_launch(execution_id):
                result = launch(execution_id)
                if "recovery_directory" in result:
                    from supervisor_evidence import verify_terminal
                    if result.get('commit') != revision:
                        raise UncertainExecution('terminal revision mismatch')
                    verify_terminal(plan, result)
                return result
            from execution_journal import identity
            return guarded_execute(output, verified_launch, bind_id=True, evidence=identity(plan, revision))
        result, _ = run(plan, repo, output, workers=workers, policy=policy,
                        cancel=cancel, cgroup_parent=cgroup_parent)
        return result
    return execute

class Session:
    def __init__(self, authorization=None, principal=None, execute=None):
        self.state="new"
        self.authorization=authorization
        self.principal=principal
        self.execute=execute
        self._active={}
        self._closed=False
        self._recovery_required=False
        self._lock=threading.Lock()

    @property
    def execution_enabled(self):
        return self.authorization is not None and self.principal is not None and callable(self.execute)

    def cancel(self, request_id):
        if type(request_id) not in (str,int):
            return
        with self._lock:
            event=self._active.get(request_id)
            if event is not None:
                event.set()

    def close(self):
        with self._lock:
            self._closed=True
            for event in self._active.values():
                event.set()

    def dispatch(self,message,cancel=None):
        return dispatch(message,self,cancel)

    def run_approved(self, request_id, plan, cancel=None, *, redeem=None):
        event=cancel if cancel is not None else threading.Event()
        with self._lock:
            if self._recovery_required:
                raise UncertainExecution("session quarantined; recovery required")
            if self._closed:
                return {"status":"cancelled"}, True
            if request_id in self._active:
                raise ValueError("duplicate active request")
            self._active[request_id]=event
        try:
            if event.is_set():
                return {"status":"cancelled"}, True
            if redeem is not None:
                plan=redeem()
            if event.is_set():
                return {"status":"cancelled"}, True
            outcome=self.execute(plan, event)
            return outcome, event.is_set()
        except UncertainExecution:
            with self._lock:
                self._recovery_required=True
                for active in self._active.values():
                    active.set()
            raise
        finally:
            with self._lock:
                del self._active[request_id]

def dispatch(message,session,cancel=None):
    if not isinstance(message,dict) or message.get("jsonrpc")!="2.0":
        return {"jsonrpc":"2.0","id":None,"error":{"code":-32600,"message":"Invalid request"}}
    if not isinstance(message.get("method"),str):
        return {"jsonrpc":"2.0","id":None,"error":{"code":-32600,"message":"Invalid request"}}
    if "id" not in message:
        if (message["method"]=="notifications/initialized" and session.state=="initializing"
                and isinstance(message.get("params",{}),dict)):
            session.state="ready"
        if message["method"]=="notifications/cancelled" and session.state=="ready":
            params=message.get("params",{})
            if isinstance(params,dict) and type(params.get("requestId")) in (str,int):
                session.cancel(params["requestId"])
        return None
    if type(message["id"]) not in (str,int):
        return {"jsonrpc":"2.0","id":None,"error":{"code":-32600,"message":"Invalid request ID"}}
    response={"jsonrpc":"2.0","id":message["id"]}
    method=message.get("method")
    params=message.get("params",{})
    try:
        if not isinstance(params,dict):
            return dict(response,error={"code":-32602,"message":"Invalid params"})
        if method=="initialize":
            if session.state!="new" or not isinstance(params.get("protocolVersion"),str) or not isinstance(params.get("capabilities"),dict) or not isinstance(params.get("clientInfo"),dict):
                return dict(response,error={"code":-32602,"message":"Invalid initialization"})
            session.state="initializing"
            result={"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"drm-engineering","version":"0.1.0"}}
        elif method=="ping":
            result={}
        elif session.state!="ready":
            return dict(response,error={"code":-32002,"message":"Session not initialized"})
        elif method=="tools/list":
            result={"tools":[TOOL]+([EXECUTE_TOOL] if session.execution_enabled else [])}
        elif method=="tools/call" and params.get("name")=="validate_plan":
            try:
                result={"content":[{"type":"text","text":json.dumps({"layers":layers(params["arguments"]["plan"])})}]}
            except (ValueError,KeyError,TypeError):
                result={"content":[{"type":"text","text":"Invalid engineering plan"}],"isError":True}
        elif method=="tools/call" and params.get("name")=="execute_plan" and session.execution_enabled:
            try:
                args=params["arguments"]
                if not isinstance(args,dict) or set(args)!={"plan","approval"}:
                    raise ValueError("invalid arguments")
                plan=args["plan"]
                layers(plan)
                scope=sorted({row["request"]["task"] for row in plan["tasks"]})
                def redeem():
                    approved=session.authorization.redeem(session.principal,args["approval"],plan,scope)
                    layers(approved)
                    return approved
            except (ValueError,KeyError,TypeError,PermissionError,RecursionError):
                return dict(response,result={"content":[{"type":"text","text":"Execution denied"}],"isError":True})
            try:
                outcome,cancelled=session.run_approved(message["id"],plan,cancel,redeem=redeem)
                if cancelled:
                    result={"content":[{"type":"text","text":"Execution cancelled"}],"isError":True}
                else:
                    result={"content":[{"type":"text","text":json.dumps(outcome,allow_nan=False)}]}
            except UncertainExecution:
                result={"content":[{"type":"text","text":json.dumps({"status":"uncertain","retry_safe":False,"recovery_required":True})}],"isError":True}
            except PermissionError:
                result={"content":[{"type":"text","text":"Execution denied"}],"isError":True}
            except Exception:
                try:
                    logging.getLogger(__name__).warning("approved execution failed")
                except Exception:
                    pass  # Diagnostics must not replace the protocol error.
                result={"content":[{"type":"text","text":"Execution failed"}],"isError":True}
        else:
            return dict(response,error={"code":-32601,"message":"Method not found"})
        return dict(response,result=result)
    except (AttributeError,TypeError):
        return dict(response,error={"code":-32602,"message":"Invalid params"})

def main():
    session=Session()
    while True:
        line=sys.stdin.buffer.readline(262145)
        if not line:
            break
        if len(line)>262144:
            return 2
        try:
            result=session.dispatch(json.loads(line))
        except (ValueError,RecursionError):
            result={"jsonrpc":"2.0","id":None,"error":{"code":-32700,"message":"Parse error"}}
        if result is not None:
            print(json.dumps(result),flush=True)
    return 0

if __name__=="__main__":
    raise SystemExit(main())
