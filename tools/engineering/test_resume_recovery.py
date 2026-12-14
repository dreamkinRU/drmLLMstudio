import unittest
from agent_resume import Checkpoint
from resume_evidence import Intent, Evidence
from resume_journal import Journal
from resume_recovery import recover

class Backend:
    def __init__(self, journal):
        self.raw = journal.encode()
        self.token = 0
    def read(self):
        return self.raw, self.token
    def cas(self, token, raw):
        if token != self.token:
            raise RuntimeError("conflict")
        self.raw = raw
        self.token += 1

class RecoveryTests(unittest.TestCase):
    def setUp(self):
        self.j = Journal(Checkpoint(133, "a"*40))
        self.i = Intent("op", "PR", "a"*40, "inspect", "CI")

    def test_ready(self):
        self.assertEqual(recover(Backend(self.j), lambda _: self.fail()).status, "READY")

    def test_missing_evidence(self):
        b = Backend(self.j.begin(self.i, 0))
        self.assertEqual(recover(b, lambda _: None).status, "BLOCKED")
        self.assertEqual(b.token, 0)

    def test_recovered(self):
        b = Backend(self.j.begin(self.i, 0))
        self.assertEqual(recover(b, lambda i: Evidence(i, "b"*40, "remote")).status, "RECOVERED")
        self.assertEqual(Journal.decode(b.raw).checkpoint.revision, 2)
        self.assertEqual(recover(b, lambda _: self.fail()).next_action, "CI")
