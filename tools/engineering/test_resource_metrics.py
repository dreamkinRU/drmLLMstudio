import os
import unittest
from resource_metrics import sample, delta

class MetricsTests(unittest.TestCase):
    def test_delta(self):
        result = delta(sample(), sample())
        self.assertGreaterEqual(result["wall_ms"], 0)
        if os.name == "posix":
            self.assertGreaterEqual(result["child_cpu_seconds"], 0)
        else:
            self.assertIsNone(result["child_cpu_seconds"])
