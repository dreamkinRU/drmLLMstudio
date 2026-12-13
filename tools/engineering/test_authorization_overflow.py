import unittest
from unittest.mock import patch
from execution_authorization import Authorization, Principal


class AuthorizationOverflowTests(unittest.TestCase):
    def test_overflow_denies_without_consuming_token(self):
        auth = Authorization()
        principal = Principal("local")
        plan = {"tasks": []}
        token = auth.approve(principal, plan, ["test"])
        with patch("execution_authorization.canonical", side_effect=OverflowError):
            with self.assertRaises(PermissionError):
                auth.redeem(principal, token, plan, ["test"])
        self.assertEqual(auth.redeem(principal, token, plan, ["test"]), plan)
