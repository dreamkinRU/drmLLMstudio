import json
import unittest
from resume_claim import claim

class Backend:
    def __init__(self):
        self.raw=json.dumps({"version":1,"tasks":[{"id":1,"resources":["core"],"dependencies":[]},{"id":2,"resources":["docs"],"dependencies":[]}],"claims":{}}).encode()
        self.writes=0
    def read(self):
        return self.raw,self.writes
    def cas(self,token,raw):
        if token!=self.writes:
            raise RuntimeError("conflict")
        self.raw=raw
        self.writes+=1

class ClaimTests(unittest.TestCase):
    def test_replay(self):
        b=Backend()
        self.assertEqual(claim(b,"agent",set()).id,1)
        self.assertEqual(claim(b,"agent",set()).id,1)
        self.assertEqual(b.writes,1)
    def test_independent(self):
        b=Backend()
        claim(b,"a",set())
        self.assertEqual(claim(b,"b",set()).id,2)
    def test_conflict(self):
        b=Backend()
        def fail(*args):
            raise RuntimeError("conflict")
        b.cas=fail
        with self.assertRaises(RuntimeError):
            claim(b,"a",set())
        self.assertEqual(b.writes,0)
