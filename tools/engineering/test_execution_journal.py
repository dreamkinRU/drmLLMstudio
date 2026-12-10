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
                append(path,{"task":"a","result":{"status":"passed"}})
            with self.assertRaises(ValueError):
                read(path,plan,"rev")
