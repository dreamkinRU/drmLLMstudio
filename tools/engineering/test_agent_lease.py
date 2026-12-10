import unittest
from agent_lease import acquire, renew, release, validate, version_key

class LeaseTests(unittest.TestCase):
    def test_expiry_fences_previous_owner(self):
        a = acquire(None, "a", 0, 10)
        with self.assertRaises(ValueError):
            acquire(a, "b", 9, 10)
        b = acquire(a, "b", 10, 10)
        self.assertEqual(b.fence, 2)
        with self.assertRaises(ValueError):
            release(b, "a", a.fence, 11)
        validate(b, "b", 2, 11)

    def test_release_preserves_fence(self):
        a = acquire(None, "a", 0, 10)
        a = renew(a, "a", 1, 5, 10)
        a = release(a, "a", 1, 6)
        self.assertEqual(acquire(a, "a", 6, 10).fence, 2)

    def test_version(self):
        self.assertEqual(version_key("0.1.0-rc.1"), "version/0.1.0-rc.1")
        with self.assertRaises(ValueError):
            version_key("../main")

if __name__ == "__main__":
    unittest.main()
