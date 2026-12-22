import unittest
from unittest.mock import patch
from agent_clock import wall_seconds

class ClockTests(unittest.TestCase):
    def test_wall_clock_returns_unix_seconds(self):
        with patch("agent_clock.time.time_ns", return_value=1_999_999_999):
            self.assertEqual(wall_seconds(), 1)

if __name__ == "__main__":
    unittest.main()
