import tempfile
import unittest
from pathlib import Path
from execution_journal import append, identity, read

class JournalTests(unittest.TestCase):
    def test_partial_tail_and_identity(self):
        plan={"tasks":[{"id":"a"}]}
        with tempfile.TemporaryDirectory() as root:
            path=Path(root)/"journal"
            append(path,identity(plan,"rev"))
            append(path,{"task":"a","result":{"status":"passed","exit_code":0}})
            with path.open("ab") as stream:
                stream.write(b'{"task":')
            self.assertEqual(read(path,plan,"rev"),({"a":{"status":"passed","exit_code":0}},True))
            with self.assertRaisesRegex(ValueError,"identity mismatch"):
                read(path,plan,"other")
    def test_duplicate_rejected(self):
        plan={"tasks":[{"id":"a"}]}
        with tempfile.TemporaryDirectory() as root:
            path=Path(root)/"journal"
            append(path,identity(plan,"rev"))
            for _ in range(2):
                append(path,{"task":"a","result":{"status":"passed","exit_code":0}})
            with self.assertRaises(ValueError):
                read(path,plan,"rev")


    def test_invalid_terminal_results(self):
        from execution_journal import validate_result
        for row in ({"status":"passed","exit_code":True},
                    {"status":"passed","exit_code":1},
                    {"status":"failed","exit_code":0},
                    {"status":"blocked","exit_code":0},
                    {"status":"error","error_type":""}):
            with self.subTest(row=row), self.assertRaises(ValueError):
                validate_result(row)


    def test_cancelled_result_roundtrip(self):
        plan={"tasks":[{"id":"a"}]}
        with tempfile.TemporaryDirectory() as root:
            path=Path(root)/"journal"
            append(path,identity(plan,"rev"))
            append(path,{"task":"a","result":{"status":"cancelled"}})
            self.assertEqual(read(path,plan,"rev"),({"a":{"status":"cancelled"}},False))
