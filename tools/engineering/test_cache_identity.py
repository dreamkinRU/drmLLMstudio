import unittest
from cache_identity import REQUIRED, identity, acceptance

class CacheIdentityTests(unittest.TestCase):
    def setUp(self):
        self.inputs = {k: "a"*64 if k.endswith("sha256") else "observed" for k in REQUIRED}

    def test_revision_is_not_compatibility(self):
        a = identity("cpu", "a"*40, self.inputs)
        b = identity("cpu", "b"*40, self.inputs)
        self.assertEqual(a["compatibility_sha256"], b["compatibility_sha256"])
        self.assertNotEqual(a["source_sha"], b["source_sha"])
        self.assertFalse(a["cache_authorized"])

    def test_every_input_invalidates(self):
        a = identity("cpu", "a"*40, self.inputs)
        for key in REQUIRED:
            with self.subTest(key=key):
                changed = dict(self.inputs, **{key: "b"*64})
                self.assertNotEqual(a["compatibility_sha256"],
                    identity("cpu", "a"*40, changed)["compatibility_sha256"])

    def test_modes_separate(self):
        self.assertNotEqual(identity("cpu", "a"*40, self.inputs)["compatibility_sha256"],
                            identity("vulkan", "a"*40, self.inputs)["compatibility_sha256"])

    def test_missing_and_unknown_fail(self):
        for key in REQUIRED:
            with self.assertRaises(ValueError):
                identity("cpu", "a"*40, {k:v for k,v in self.inputs.items() if k != key})
        with self.assertRaises(ValueError):
            identity("cpu", "a"*40, dict(self.inputs, unknown="x"))

    def test_acceptance_is_not_verification(self):
        a = acceptance(identity("cpu", "a"*40, self.inputs), 1, 2, "c"*64)
        self.assertFalse(a["verified"])

if __name__ == "__main__":
    unittest.main()
