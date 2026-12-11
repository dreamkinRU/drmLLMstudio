import unittest
from ci_evidence import classify, report

class EvidenceTests(unittest.TestCase):
    def test_first_failure(self):
        job={"steps":[{"number":3,"conclusion":"failure"},{"number":2,"conclusion":"failure"}]}
        self.assertEqual(classify(job,{"2":"error[E1234]","3":"test result: FAILED"})["category"],"compilation")
        self.assertEqual(classify(job,{})["category"],"UNKNOWN")

    def test_metrics(self):
        start="2026-01-01T00:00:00Z"
        end="2026-01-01T00:01:00Z"
        run={"id":1,"run_attempt":1,"head_sha":"a","status":"completed","conclusion":"success","created_at":start,"run_started_at":start}
        jobs=[{"id":i,"started_at":start,"completed_at":end,"conclusion":"success"} for i in (1,2)]
        row={"run":run,"jobs":jobs}
        result=report([row,row])
        self.assertEqual(result["workflow_time"]["known_seconds"],60)
        self.assertEqual(result["job_time"]["known_seconds"],120)
        jobs[0]["completed_at"]=None
        self.assertEqual(report([row])["workflow_time"]["known"],0)
