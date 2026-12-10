import unittest
from agent_resume import Checkpoint
from resume_evidence import Intent, Evidence
from resume_journal import Journal, persist

class JournalTests(unittest.TestCase):
    def setUp(self):
        self.j = Journal(Checkpoint(133, "a"*40))
        self.i = Intent("op", "PR 133", "a"*40, "read head", "inspect CI")

    def test_recover_and_confirm(self):
        pending = Journal.decode(self.j.begin(self.i, 0).encode())
        evidence = Evidence(self.i, "b"*40, "commit")
        done = Journal.decode(pending.confirm(evidence, 1).encode())
        self.assertEqual(done.checkpoint.revision, 2)
        self.assertEqual(done.evidence, (evidence,))
        self.assertIs(done.begin(self.i, 2), done)
        self.assertIs(done.confirm(evidence, 2), done)

    def test_reused_id(self):
        pending = self.j.begin(self.i, 0)
        other = Intent("op", "different", "a"*40, "verify", "next")
        with self.assertRaises(ValueError):
            pending.begin(other, 1)

    def test_stale_head(self):
        with self.assertRaises(ValueError):
            self.j.begin(Intent("op", "target", "b"*40, "verify", "next"), 0)

    def test_mismatch(self):
        with self.assertRaises(ValueError):
            Journal(self.j.checkpoint, self.i)
