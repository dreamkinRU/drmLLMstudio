import unittest
from unittest.mock import patch
from execution_authorization import Authorization, Principal


class AuditFailureTests(unittest.TestCase):
    def test_redeem_with_broken_audit(self):
        auth = Authorization()
        principal = Principal("local")
        plan = {"tasks": []}
        token = auth.approve(principal, plan, ["test"])
        with patch("execution_authorization.logging.getLogger", side_effect=RuntimeError("sink")):
            self.assertEqual(auth.redeem(principal, token, plan, ["test"]), plan)
            with self.assertRaises(PermissionError):
                auth.redeem(principal, token, plan, ["test"])

    def test_oversized_ttl(self):
        with self.assertRaises(ValueError):
            Authorization().approve(Principal("local"), {}, ["test"], 10**1000)
