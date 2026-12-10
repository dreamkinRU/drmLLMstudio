import unittest
from report_publication import publication

class PublicationTests(unittest.TestCase):
    def test_publication(self):
        repo="owner/repo"
        sha="a"*40
        report={"commit":sha,"run_id":12,"attempt":1,"pr_number":3}
        pr={"number":3,"state":"open","head":{"sha":sha},"base":{"repo":{"full_name":repo}}}
        run={"event":"pull_request","id":12,"workflow_id":7,"pull_requests":[{"number":3,"head":{"sha":sha}}],"run_attempt":1,"head_sha":sha,"status":"completed","conclusion":"success","repository":{"full_name":repo}}
        def publish(comments, current=pr):
            return publication(report,current,run,repo,7,comments,"github-actions[bot]")
        first=publish([])
        self.assertEqual(first["action"],"create")
        fake={"id":4,"user":{"login":"attacker"},"body":first["body"]}
        self.assertEqual(publish([fake])["action"],"create")
        real=dict(fake,id=5,user={"login":"github-actions[bot]"})
        self.assertEqual(publish([fake,real]),{"action":"noop","id":5,"body":first["body"]}
        )
        self.assertEqual(publish([dict(real,body=first["body"]+"\nold")])["action"],"update")
        with self.assertRaises(ValueError):
            publish([real,dict(real,id=6)])
        with self.assertRaises(ValueError):
            publish([],dict(pr,head={"sha":"b"*40}))
