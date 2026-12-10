import unittest
from resume_claim import claim
from resume_complete import complete
from test_resume_claim import Backend

HEAD="a"*40
def run(head, conclusion):
    return {"head_sha":head,"name":"tests","id":1,"run_attempt":1,"status":"completed","conclusion":conclusion}

class CompleteTests(unittest.TestCase):
    def test_stale(self):
        b=Backend()
        claim(b,"a",set())
        self.assertEqual(complete(b,"a",1,HEAD,{"tests"},[run("b"*40,"success")]),"WAITING_CI")
        self.assertEqual(b.writes,1)
    def test_failed(self):
        b=Backend()
        claim(b,"a",set())
        self.assertEqual(complete(b,"a",1,HEAD,{"tests"},[run(HEAD,"failure")]),"FAILED")
        self.assertEqual(b.writes,1)
    def test_verified(self):
        b=Backend()
        claim(b,"a",set())
        self.assertEqual(complete(b,"a",1,HEAD,{"tests"},[run(HEAD,"success")]),"VERIFIED")
        self.assertEqual(b.writes,2)
