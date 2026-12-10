import unittest
from unittest.mock import patch
from telemetry_meter import measure
from test_telemetry_contract import record


class MeterResultTests(unittest.TestCase):
    def test_post_validation_preserves_result(self):
        r = record()
        calls = []
        result = object()

        def operation():
            calls.append(1)
            r["tokens"]["cached_input"] = 101
            return result

        with self.assertLogs("telemetry_meter", level="ERROR"):
            self.assertIs(measure(r, operation), result)
        self.assertEqual(calls, [1])

    def test_invalid_preflight_does_not_execute(self):
        r = record()
        r["attempt"] = 0
        calls = []
        with self.assertRaises(ValueError):
            measure(r, lambda: calls.append(1))
        self.assertEqual(calls, [])

    def test_logging_failure_preserves_result(self):
        r = record()
        result = object()
        def operation():
            r["attempt"] = 0
            return result
        with patch("telemetry_meter.logging.getLogger", side_effect=RuntimeError("logging failed")):
            self.assertIs(measure(r, operation), result)
