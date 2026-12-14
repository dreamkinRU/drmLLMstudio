import unittest
from resume_evidence import Intent
from resume_branch import verify_file

class BranchTests(unittest.TestCase):
    def setUp(self):
        self.i = Intent("op", "file:feature:x.py:"+"c"*40, "a"*40, "branch-file-blob", "CI")
        self.commit = {"sha":"b"*40,"parents":[{"sha":"a"*40,"url":"parent"}],
                       "files_complete":True,"files":[{"filename":"x.py","status":"modified"}]}
    def verify(self, commit=None, heads=None, blob="c"*40):
        seq = iter(heads or ["b"*40,"b"*40])
        return verify_file(self.i, lambda _: next(seq), lambda _: commit if commit is not None else self.commit, lambda *_: blob)
    def test_exact(self):
        self.assertEqual(self.verify().observed_head, "b"*40)
    def test_moving_head(self):
        self.assertIsNone(self.verify(heads=["b"*40,"d"*40]))
    def test_extra_file(self):
        self.assertIsNone(self.verify({**self.commit,"files":self.commit["files"]+[{"filename":"y"}]}))
    def test_truncated(self):
        self.assertIsNone(self.verify({**self.commit,"files_complete":False}))
    def test_wrong_blob(self):
        self.assertIsNone(self.verify(blob="d"*40))
