import unittest
from executor import validate

class TaskTests(unittest.TestCase):
    def test_valid(self):
        task = {"schema": 1, "task": "core-tests", "runs": 1, "timeout_seconds": 60}
        self.assertEqual(validate(task), task)

    def test_reject(self):
        base = {"schema": 1, "task": "core-tests", "runs": 1, "timeout_seconds": 60}
        for change in ({"schema": True}, {"schema": 2}, {"task": "powershell"},
                       {"task": []}, {"runs": True}, {"runs": 0}, {"runs": 21},
                       {"timeout_seconds": 3601}, {"command": ["whoami"]}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                validate({**base, **change})
        for value in (None, [], {}, "core-tests"):
            with self.assertRaises(ValueError):
                validate(value)

if __name__ == "__main__":
    unittest.main()
