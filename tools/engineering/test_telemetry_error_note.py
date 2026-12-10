import unittest
from telemetry_meter import measure
from test_telemetry_contract import record


class ErrorNoteTests(unittest.TestCase):
    def test_broken_note(self):
        class OperationError(RuntimeError):
            def add_note(self, note):
                raise ValueError("annotation failed")
        error = OperationError("original")
        r = record()
        def operation():
            r["attempt"] = 0
            raise error
        with self.assertRaises(OperationError) as caught:
            measure(r, operation)
        self.assertIs(caught.exception, error)
