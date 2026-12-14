import json
import unittest
from resume_cycle import Cycle
from resume_telemetry import observed_cycle

class TelemetryTests(unittest.TestCase):
    def test_success(self):
        events=[]
        result=Cycle("READY",150,"private detail")
        ticks=iter([1,1.25])
        self.assertIs(observed_cycle(lambda:result,events.append,lambda:next(ticks)),result)
        self.assertEqual(json.loads(events[0])["elapsed_ms"],250)
        self.assertNotIn("private detail",events[0])
    def test_failure(self):
        events=[]
        def fail():
            raise ValueError("secret token")
        with self.assertRaises(ValueError):
            observed_cycle(fail,events.append)
        self.assertEqual(json.loads(events[0])["error_type"],"ValueError")
        self.assertNotIn("secret token",events[0])
