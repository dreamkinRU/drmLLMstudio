import unittest
from unittest.mock import Mock, patch
from mcp_bridge import Session


class DiagnosticFailureTests(unittest.TestCase):
    def test_execution_failure_with_broken_logger(self):
        session = Session(Mock(), object(), Mock())
        session.state = "ready"
        session.run_approved = Mock(side_effect=RuntimeError("worker failed"))
        message = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                   "params": {"name": "execute_plan", "arguments": {
                       "plan": {"tasks": [{"request": {"task": "test"}}]},
                       "approval": "token"}}}
        with patch("mcp_bridge.layers"), patch("mcp_bridge.logging.getLogger",
                                                side_effect=RuntimeError("logger failed")):
            response = session.dispatch(message)
        self.assertEqual(response["id"], 1)
        self.assertTrue(response["result"]["isError"])
        self.assertEqual(response["result"]["content"][0]["text"], "Execution failed")
