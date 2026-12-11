import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from execution_journal import identity
from supervisor_evidence import verify_terminal


class EvidenceTests(unittest.TestCase):
    def test_terminal_coverage_and_result(self):
        plan = {"tasks": [{"id": "a"}]}
        report = {"commit": "revision", "tasks": {"a": {"status": "cancelled"}}}
        with tempfile.TemporaryDirectory() as root:
            result = dict(report, recovery_directory=root)
            journal = Path(root) / "execution-transactions.jsonl"
            header = identity(plan, "revision")
            row = {"task": "a", "result": {"status": "cancelled"}, "files": None}
            def write(rows):
                journal.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
            with patch("supervisor_evidence.read_published_report", return_value=report):
                write([header, row])
                verify_terminal(plan, result)
                write([header])
                with self.assertRaises(ValueError):
                    verify_terminal(plan, result)
                write([header, dict(row, result={"status": "blocked"})])
                with self.assertRaises(ValueError):
                    verify_terminal(plan, result)
                write([header, row])
                with self.assertRaises(ValueError):
                    verify_terminal(plan, dict(result, commit="other"))
