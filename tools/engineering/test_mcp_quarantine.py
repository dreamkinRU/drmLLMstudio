import unittest
from unittest.mock import Mock
from mcp_bridge import Session
from process_supervisor import UncertainExecution


class QuarantineTests(unittest.TestCase):
    def test_uncertain_blocks_new_execution(self):
        execute = Mock(side_effect=UncertainExecution("lost"))
        session = Session(Mock(), Mock(), execute)
        with self.assertRaises(UncertainExecution):
            session.run_approved(1, {})
        redeem = Mock()
        with self.assertRaises(UncertainExecution):
            session.run_approved(2, {}, redeem=redeem)
        redeem.assert_not_called()
        self.assertEqual(execute.call_count, 1)
        self.assertEqual(session._active, {})
