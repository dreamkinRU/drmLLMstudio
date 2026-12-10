import unittest
from resume_evidence import Intent
from resume_verify import verify_commit

class VerifyTests(unittest.TestCase):
    def setUp(self):
        self.i = Intent("op", "commit:"+"b"*40, "a"*40, "exact-commit-parent", "CI")
        self.commit = {"sha":"b"*40, "parents":[{"sha":"a"*40}]}

    def test_exact(self):
        self.assertEqual(verify_commit(self.i, lambda _: self.commit).observed_head, "b"*40)

    def test_wrong_parent(self):
        self.assertIsNone(verify_commit(self.i, lambda _: {**self.commit, "parents":[{"sha":"c"*40}]}))

    def test_missing(self):
        self.assertIsNone(verify_commit(self.i, lambda _: None))

    def test_unsupported(self):
        i = Intent("op", "PR 133", "a"*40, "unknown", "CI")
        self.assertIsNone(verify_commit(i, lambda _: self.fail()))

    def test_merge_commit(self):
        self.assertIsNone(verify_commit(self.i, lambda _: {**self.commit, "parents":[{"sha":"a"*40},{"sha":"c"*40}]}))
