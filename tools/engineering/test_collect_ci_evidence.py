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
