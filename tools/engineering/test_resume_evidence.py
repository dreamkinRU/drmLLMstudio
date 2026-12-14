import json
import unittest
from resume_evidence import Intent, Evidence

class EvidenceTests(unittest.TestCase):
    def setUp(self):
        self.intent = Intent("op-1", "PR 133", "a"*40, "read head", "inspect CI")

    def test_encode(self):
        data = json.loads(Evidence(self.intent, "b"*40, "commit").encode())
        self.assertEqual(data["intent"]["operation"], "op-1")
        self.assertEqual(data["observed_head"], "b"*40)

    def test_invalid_intent(self):
        with self.assertRaises(ValueError):
            Intent("op", "", "a"*40, "verify", "next")
        with self.assertRaises(ValueError):
            Intent("op", "target", "bad", "verify", "next")

    def test_invalid_evidence(self):
        with self.assertRaises(ValueError):
            Evidence(self.intent, "bad", "ref")
        with self.assertRaises(ValueError):
            Evidence(self.intent, "b"*40, "")
