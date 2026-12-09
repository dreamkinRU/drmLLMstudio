import copy
import unittest
from pr_report_guard import validate

class ReportGuardTests(unittest.TestCase):
    def test_provenance(self):
        repo="owner/repo"
        sha="a"*40
        report={"commit":sha,"run_id":12,"attempt":1}
        pr={"number":3,"state":"open","head":{"sha":sha},"base":{"repo":{"full_name":repo}}}
        run={"id":12,"run_attempt":1,"head_sha":sha,"status":"completed","conclusion":"success","repository":{"full_name":repo}}
        self.assertEqual(validate(report,pr,run,repo),3)
        for key,value in [("head_sha","b"*40),("run_attempt",2),("conclusion","failure"),("status","in_progress")]:
            with self.subTest(key=key),self.assertRaises(ValueError):
                validate(report,pr,dict(run,**{key:value}),repo)
        with self.assertRaises(ValueError):
            validate(report,dict(pr,state="closed"),run,repo)
        with self.assertRaises(ValueError):
            validate(report,pr,run,"other/repo")
