import copy
import unittest
from pr_report_guard import validate

class ReportGuardTests(unittest.TestCase):
    def test_provenance(self):
        repo="owner/repo"
        sha="a"*40
        report={"commit":sha,"run_id":12,"attempt":1,"pr_number":3}
        pr={"number":3,"state":"open","head":{"sha":sha},"base":{"repo":{"full_name":repo}}}
        run={"event":"pull_request","id":12,"workflow_id":7,"pull_requests":[{"number":3,"head":{"sha":sha}}],"run_attempt":1,"head_sha":sha,"status":"completed","conclusion":"success","repository":{"full_name":repo}}
        self.assertEqual(validate(report,pr,run,repo,trusted_workflow_id=7),3)
        for key,value in [("head_sha","b"*40),("run_attempt",2),("conclusion","failure"),("status","in_progress")]:
            with self.subTest(key=key),self.assertRaises(ValueError):
                validate(report,pr,dict(run,**{key:value}),repo,trusted_workflow_id=7)
        with self.assertRaises(ValueError):
            validate(report,dict(pr,state="closed"),run,repo,trusted_workflow_id=7)
        with self.assertRaises(ValueError):
            validate(report,pr,run,"other/repo",trusted_workflow_id=7)

        for key in ("run_id","attempt","pr_number"):
            for value in (None,True,0,"1"):
                with self.subTest(key=key,value=value),self.assertRaises(ValueError):
                    validate(dict(report,**{key:value}),pr,run,repo,trusted_workflow_id=7)
            missing=dict(report)
            del missing[key]
            with self.assertRaises(ValueError):
                validate(missing,pr,run,repo,trusted_workflow_id=7)
        for changes in ({"event":"push"},{"event":None},{"workflow_id":8},{"workflow_id":True},{"pull_requests":[]},
                        {"pull_requests":[{"number":4,"head":{"sha":sha}}]},
                        {"pull_requests":[{"number":3,"head":{"sha":"b"*40}}]},
                        {"id":True},{"run_attempt":True}):
            with self.subTest(changes=changes),self.assertRaises(ValueError):
                validate(report,pr,dict(run,**changes),repo,trusted_workflow_id=7)
