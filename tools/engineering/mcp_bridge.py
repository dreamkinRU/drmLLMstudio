"""Minimal read-only MCP stdio bridge; no execution or filesystem tools."""
import json
import sys
from task_dag import layers

TOOL={"name":"validate_plan","description":"Validate a local engineering plan and return dependency layers without executing it.","inputSchema":{"type":"object","properties":{"plan":{"type":"object"}},"required":["plan"],"additionalProperties":False}}

def dispatch(message):
    if not isinstance(message,dict) or message.get("jsonrpc")!="2.0":
        return {"jsonrpc":"2.0","id":None,"error":{"code":-32600,"message":"Invalid request"}}
    if "id" not in message:
        return None
    response={"jsonrpc":"2.0","id":message["id"]}
    method=message.get("method")
    params=message.get("params",{})
    try:
        if method=="initialize":
            result={"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"drm-engineering","version":"0.1.0"}}
        elif method=="ping":
            result={}
        elif method=="tools/list":
            result={"tools":[TOOL]}
        elif method=="tools/call" and params.get("name")=="validate_plan":
            try:
                result={"content":[{"type":"text","text":json.dumps({"layers":layers(params["arguments"]["plan"])})}]}
            except (ValueError,KeyError,TypeError):
                result={"content":[{"type":"text","text":"Invalid engineering plan"}],"isError":True}
        else:
            return dict(response,error={"code":-32601,"message":"Method not found"})
        return dict(response,result=result)
    except (AttributeError,TypeError):
        return dict(response,error={"code":-32602,"message":"Invalid params"})

def main():
    while True:
        line=sys.stdin.buffer.readline(262145)
        if not line:
            break
        if len(line)>262144:
            return 2
        try:
            result=dispatch(json.loads(line))
        except (ValueError,RecursionError):
            result={"jsonrpc":"2.0","id":None,"error":{"code":-32700,"message":"Parse error"}}
        if result is not None:
            print(json.dumps(result),flush=True)
    return 0

if __name__=="__main__":
    raise SystemExit(main())
