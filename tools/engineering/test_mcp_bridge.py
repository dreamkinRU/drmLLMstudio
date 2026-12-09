import unittest
from mcp_bridge import dispatch

class BridgeTests(unittest.TestCase):
    def test_tools(self):
        def call(method,params=None):
            return dispatch({"jsonrpc":"2.0","id":1,"method":method,"params":params or {}})
        self.assertEqual(call("tools/list")["result"]["tools"][0]["name"],"validate_plan")
        self.assertTrue(call("tools/call",{"name":"validate_plan","arguments":{"plan":{}}})["result"]["isError"])
        self.assertEqual(call("execute")["error"]["code"],-32601)
