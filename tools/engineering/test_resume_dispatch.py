import unittest
from resume_cycle import Cycle
from resume_dispatch import dispatch
from test_resume_claim import Backend

class DispatchTests(unittest.TestCase):
    def test_reserved(self):
        b=Backend()
        d=Cycle("READY",1,"next")
        self.assertEqual(dispatch(d,b,"a",set()).status,"RESERVED")
        self.assertEqual(dispatch(d,b,"a",set()).status,"RESERVED")
        self.assertEqual(b.writes,1)
    def test_wait(self):
        b=Backend()
        d=Cycle("WAITING_CI",None,"wait")
        self.assertEqual(dispatch(d,b,"a",set()),d)
        self.assertEqual(b.writes,0)
    def test_stale(self):
        b=Backend()
        d=Cycle("READY",1,"next")
        dispatch(d,b,"a",set())
        self.assertEqual(dispatch(d,b,"b",set()).status,"RETRY")
        self.assertEqual(b.writes,1)
