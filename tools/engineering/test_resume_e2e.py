import unittest
from unittest.mock import Mock
from agent_resume import Checkpoint
from resume_evidence import Intent
from resume_journal import Journal, persist
from resume_remote import RemoteEvidence
from resume_recovery import recover

class EndToEnd(unittest.TestCase):
    def test_restart_after_uncertain_write(self):
        backend = Mock()
        backend.url = "https://api.github.com/repos/a/b/contents/state"
        state = [Journal(Checkpoint(133, "a"*40)).encode(), 0]
        backend.read.side_effect = lambda: tuple(state)
        def cas(token, raw):
            self.assertEqual(token, state[1])
            state[:] = [raw, token+1]
        backend.cas.side_effect = cas
        intent = Intent("op","file:feature:x.py:"+"c"*40,"a"*40,"branch-file-blob","CI")
        persist(backend, 0, lambda j: j.begin(intent, 0))
        # External write succeeded, but its response was lost.
        backend._request.side_effect = [
            {"object":{"sha":"b"*40}},
            {"sha":"b"*40,"parents":[{"sha":"a"*40}],
             "files":[{"filename":"x.py","status":"modified"}]},
            {"type":"file","sha":"c"*40},
            {"object":{"sha":"b"*40}},
        ]
        self.assertEqual(recover(backend, RemoteEvidence(backend,"a/b").verify).status,"RECOVERED")
        self.assertEqual(Journal.decode(state[0]).checkpoint.completed, ("op",))
        self.assertEqual(recover(backend, RemoteEvidence(backend,"a/b").verify).status,"READY")
        self.assertEqual(backend._request.call_count,4)
        self.assertEqual(state[1],2)
