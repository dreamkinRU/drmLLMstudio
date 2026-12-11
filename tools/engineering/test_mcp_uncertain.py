import json
import unittest
from unittest.mock import Mock, patch
from mcp_bridge import Session
from process_supervisor import UncertainExecution


class UncertainTests(unittest.TestCase):
    def test_uncertain_response(self):
        session = Session(Mock(), Mock(), Mock())
        session.state = "ready"
        session.run_approved = Mock(side_effect=UncertainExecution("lost"))
        request = {"jsonrpc":"2.0","id":1,"method":"tools/call",
                   "params":{"name":"execute_plan","arguments":{"plan":{"tasks":[]},"approval":"token"}}}
        with patch("mcp_bridge.layers"):
            result = session.dispatch(request)["result"]
        self.assertTrue(result["isError"])
        self.assertEqual(json.loads(result["content"][0]["text"]),
                         {"status":"uncertain","retry_safe":False,"recovery_required":True})
