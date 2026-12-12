import io
import unittest
from zipfile import ZipFile
from collect_ci_evidence import collect

class CollectionTests(unittest.TestCase):
    def test_archive_and_missing(self):
        def reader(path, token):
            if "/jobs?" in path:
                return {"total_count":1,"jobs":[{"id":2,"name":"Core","conclusion":"failure","steps":[{"number":3,"conclusion":"failure"}]}]}
            return {"id":1,"run_attempt":1,"status":"completed"}
        data=io.BytesIO()
        with ZipFile(data,"w") as z:
            z.writestr("Core/3_Test.txt","test result: FAILED")
        result=collect("a/b",1,1,"token",reader,lambda *_:data.getvalue())
        self.assertEqual(result["logs"]["2"]["3"],"test result: FAILED")
        result=collect("a/b",1,1,"token",reader,lambda *_:b"invalid")
        self.assertEqual(result["logs"],{})

    def test_discovery(self):
        from collect_ci_evidence import discover
        sha = "a"*40
        def reader(path, token):
            return {"total_count":1,"workflow_runs":[{"id":7,"head_sha":sha,"event":"pull_request","run_attempt":2}]}
        self.assertEqual(discover("a/b",sha,"pull_request","token",reader),[(7,1),(7,2)])
        with self.assertRaises(ValueError):
            discover("a/b","b"*40,"pull_request","token",reader)

    def test_success_does_not_download_archive(self):
        def reader(path, token):
            if "/jobs?" in path:
                return {"total_count": 1, "jobs": [{"id": 2, "conclusion": "success"}]}
            return {"id": 1, "run_attempt": 1, "status": "completed"}
        def forbidden(*args):
            self.fail("successful run must not download logs")
        self.assertEqual(collect("a/b", 1, 1, "token", reader, forbidden)["logs"], {})
