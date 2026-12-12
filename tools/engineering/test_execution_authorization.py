import unittest
from concurrent.futures import ThreadPoolExecutor
from execution_authorization import Authorization, Principal

class AuthorizationTests(unittest.TestCase):
    def setUp(self):
        self.now = 0
        self.auth = Authorization(lambda: self.now)
        self.p = Principal("host")
        self.plan = {"tasks": []}
        self.scope = ["core-tests"]
        self.token = self.auth.approve(self.p, self.plan, self.scope)

    def redeem(self):
        return self.auth.redeem(self.p, self.token, self.plan, self.scope)

    def test_binding_and_replay(self):
        for p, plan, scope in [(Principal("host"), self.plan, self.scope),
                               (self.p, {"tasks":[1]}, self.scope),
                               (self.p, self.plan, ["other"]),
                               (self.p, None, self.scope)]:
            with self.assertRaises(PermissionError):
                self.auth.redeem(p, self.token, plan, scope)
        self.assertEqual(self.redeem(), self.plan)
        with self.assertRaises(PermissionError):
            self.redeem()

    def test_audit_redacts_credentials(self):
        with self.assertLogs("execution_authorization", level="INFO") as logs:
            self.redeem()
            with self.assertRaises(PermissionError):
                self.redeem()
        self.assertIn("redeemed", logs.output[0])
        self.assertIn("denied", logs.output[1])
        self.assertNotIn(self.token, " ".join(logs.output))

    def test_expiry(self):
        self.now = 60
        with self.assertRaises(PermissionError):
            self.redeem()

    def test_concurrent_redemption(self):
        def attempt(_):
            try:
                self.redeem()
                return 1
            except PermissionError:
                return 0
        with ThreadPoolExecutor(max_workers=8) as pool:
            self.assertEqual(sum(pool.map(attempt, range(32))), 1)

    def test_principal_subclass_rejected(self):
        class Derived(Principal):
            pass
        with self.assertRaises(ValueError):
            self.auth.approve(Derived("host"), self.plan, self.scope)

    def test_invalid_principal_identity(self):
        for identity in (None, 1, True, [], ""):
            with self.assertRaises(ValueError):
                self.auth.approve(Principal(identity), self.plan, self.scope)

if __name__ == "__main__":
    unittest.main()
