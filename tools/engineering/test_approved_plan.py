import unittest
from approved_plan import Approval

class ApprovalTests(unittest.TestCase):
    def test_exact_once(self):
        plan={"schema":1,"tasks":[{"id":"a","depends_on":[],"request":{"schema":1,"task":"web-gateway-tests","runs":1,"timeout_seconds":10}}]}
        approval=Approval(plan,lambda p:p)
        changed=dict(plan,tasks=[dict(plan["tasks"][0],id="b")])
        with self.assertRaises(PermissionError):
            approval.execute(changed)
        self.assertEqual(approval.execute(plan),plan)
        with self.assertRaises(PermissionError):
            approval.execute(plan)
