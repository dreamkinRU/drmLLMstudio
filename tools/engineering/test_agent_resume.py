import unittest
from agent_resume import Checkpoint

class ResumeTests(unittest.TestCase):
    def setUp(self):
        self.initial = Checkpoint(150, "a" * 40)

    def test_replay(self):
        pending = self.initial.begin("write-1", 0)
        self.assertIs(pending.begin("write-1", 1), pending)
        done = pending.confirm("write-1", "b" * 40, 1)
        self.assertIs(done.begin("write-1", 2), done)
        self.assertEqual(done.head, "b" * 40)

    def test_stale(self):
        with self.assertRaises(ValueError):
            self.initial.begin("write-1", 0).begin("write-2", 0)

    def test_pending(self):
        pending = self.initial.begin("write-1", 0)
        with self.assertRaises(ValueError):
            pending.begin("write-2", 1)
        with self.assertRaises(ValueError):
            pending.confirm("write-2", "b" * 40, 1)

    def test_invalid_sha(self):
        with self.assertRaises(ValueError):
            self.initial.begin("write-1", 0).confirm("write-1", "bad", 1)

if __name__ == "__main__":
    unittest.main()
