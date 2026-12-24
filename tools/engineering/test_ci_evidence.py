import unittest
from ci_evidence import classify, evidence_route, report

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

    def test_cycle(self):
        from ci_evidence import cycle_metric
        start="2026-01-01T00:00:00Z"
        cycle={"sha":"a","started_at":start,"required_workflows":[1,2]}
        a={"sha":"a","workflow_id":1,"identity":(1,1),"conclusion":"success","completed_at":"2026-01-01T00:01:00Z"}
        b=dict(a,workflow_id=2,identity=(2,1),completed_at="2026-01-01T00:02:00Z")
        self.assertEqual(cycle_metric([a],cycle)["status"],"PARTIAL")
        self.assertEqual(cycle_metric([a,b],cycle)["seconds"],120)
        self.assertIsNone(cycle_metric([a,b,dict(b,identity=(2,2),conclusion="cancelled")],cycle)["seconds"])

    def test_incomplete_attempt_history(self):
        from ci_evidence import cycle_metric
        cycle={"sha":"a","started_at":"2026-01-01T00:00:00Z","required_workflows":[1]}
        a={"sha":"a","workflow_id":1,"identity":(1,2),"conclusion":"success","completed_at":"2026-01-01T00:02:00Z"}
        self.assertEqual(cycle_metric([a],cycle)["status"],"PARTIAL")
        self.assertEqual(cycle_metric([dict(a,identity=(1,1),conclusion="failure"),a],cycle)["seconds"],120)
        self.assertEqual(cycle_metric([a],dict(cycle,required_workflows=[]))["status"],"PARTIAL")

    def test_explicit_gate_profile(self):
        from ci_evidence import REQUIRED_GATES, gate_coverage
        self.assertEqual(len(REQUIRED_GATES), 2)
        self.assertEqual(gate_coverage([])["status"], "PARTIAL")
        self.assertEqual(gate_coverage([])["verified"], 0)

    def test_gate_requires_complete_attempts_and_latest_success(self):
        from ci_evidence import gate_coverage
        profile = {1: "gate"}
        second = {"sha": "a", "workflow_id": 1, "identity": (8, 2),
                  "conclusion": "success", "completed_at": "2026-01-01T00:02:00Z"}
        self.assertEqual(gate_coverage([second], profile)["status"], "PARTIAL")
        first = dict(second, identity=(8, 1), conclusion="failure")
        self.assertEqual(gate_coverage([first, second], profile)["status"], "PASS")
        failed = dict(second, identity=(9, 1), conclusion="failure")
        self.assertEqual(gate_coverage([first, second, failed], profile)["status"], "NOT_VERIFIED")
        pending = dict(second, identity=(9, 1), conclusion=None, completed_at=None)
        self.assertEqual(gate_coverage([first, second, pending], profile)["status"], "PARTIAL")

    def test_cycle_rejects_invalid_or_precycle_completion(self):
        from ci_evidence import cycle_metric
        cycle = {"sha":"a","started_at":"2026-01-01T00:01:00Z","required_workflows":[1,2]}
        a = {"sha":"a","workflow_id":1,"identity":(1,1),"conclusion":"success",
             "completed_at":"2026-01-01T00:00:00Z"}
        b = dict(a, workflow_id=2, identity=(2,1), completed_at="2026-01-01T00:02:00Z")
        self.assertEqual(cycle_metric([a,b],cycle)["status"],"PARTIAL")
        self.assertEqual(cycle_metric([dict(a,completed_at="invalid"),b],cycle)["status"],"PARTIAL")
        self.assertEqual(cycle_metric([dict(a,completed_at=b["completed_at"]),b],cycle)["seconds"],60)

    def test_cycle_pending_and_failed_gate(self):
        from ci_evidence import cycle_metric
        cycle = {"sha":"a","started_at":"2026-01-01T00:00:00Z","required_workflows":[1]}
        a = {"sha":"a","workflow_id":1,"identity":(1,1),"conclusion":None,"completed_at":None}
        self.assertEqual(cycle_metric([a],cycle)["status"],"PARTIAL")
        self.assertEqual(cycle_metric([dict(a,conclusion="failure")],cycle)["status"],"NOT_VERIFIED")

    def test_lightweight_route_is_not_reported_as_full_pass(self):
        start = "2026-01-01T00:00:00Z"
        run = {"id": 1, "run_attempt": 1, "head_sha": "a", "workflow_id": 1,
               "status": "completed", "conclusion": "success", "created_at": start, "run_started_at": start}
        record = {"run": run, "jobs": [
            {"id": 1, "name": "Scope / Fast route", "conclusion": "success", "started_at": start, "completed_at": start},
            {"id": 2, "name": "Core / Windows", "conclusion": "skipped", "started_at": start, "completed_at": start},
        ]}
        self.assertEqual(evidence_route([record]), "lightweight")
        result = report([record])
        self.assertEqual(result["route"], "lightweight")
        self.assertEqual(result["gates"]["status"], "NOT_APPLICABLE")
        record["jobs"].append({"id": 3, "name": "Core / Windows", "conclusion": "success", "started_at": start, "completed_at": start})
        self.assertEqual(evidence_route([record]), "full")
