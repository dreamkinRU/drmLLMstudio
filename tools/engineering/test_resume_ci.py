import unittest
from resume_ci import ci_decision

class CITests(unittest.TestCase):
    def run_record(self, **kw):
        return dict({"head_sha":"a"*40,"name":"test","id":1,"status":"completed","conclusion":"success"},**kw)
    def test_success(self):
        self.assertEqual(ci_decision("a"*40,["test"],[self.run_record()]),"VERIFIED")
    def test_stale(self):
        self.assertEqual(ci_decision("a"*40,["test"],[self.run_record(head_sha="b"*40)]),"WAITING_CI")
    def test_missing(self):
        self.assertEqual(ci_decision("a"*40,["test","windows"],[self.run_record()]),"WAITING_CI")
    def test_failure(self):
        self.assertEqual(ci_decision("a"*40,["test"],[self.run_record(conclusion="failure")]),"FAILED")
    def test_rerun(self):
        self.assertEqual(ci_decision("a"*40,["test"],[self.run_record(),self.run_record(run_attempt=2,status="in_progress",conclusion=None)]),"WAITING_CI")
