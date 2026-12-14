import unittest
from agent_resume import Checkpoint
from resume_store import encode, decode, transition

class MemoryBackend:
    def __init__(self, state):
        self.raw = encode(state)
        self.token = 0
        self.interrupt = False
    def read(self):
        return self.raw, self.token
    def cas(self, token, raw):
        if token != self.token:
            raise ValueError("stale token")
        self.raw = raw
        self.token += 1
        if self.interrupt:
            raise ConnectionError("response lost")

class StoreTests(unittest.TestCase):
    def setUp(self):
        self.state = Checkpoint(150, "a" * 40)
        self.store = MemoryBackend(self.state)

    def test_roundtrip(self):
        self.assertEqual(decode(encode(self.state)), self.state)

    def test_duplicate_key(self):
        with self.assertRaises(ValueError):
            decode('{"task":1,"task":2}')

    def test_stale_writer(self):
        def race(before):
            self.store.cas(0, encode(before.begin("other", 0)))
            return before.begin("mine", 0)
        with self.assertRaises(ValueError):
            transition(self.store, 0, race)
        self.assertEqual(decode(self.store.raw).pending, "other")

    def test_lost_response(self):
        self.store.interrupt = True
        with self.assertRaises(ConnectionError):
            transition(self.store, 0, lambda s: s.begin("write", 0))
        recovered = decode(self.store.read()[0])
        self.assertEqual(recovered.pending, "write")
        self.assertEqual(recovered.revision, 1)
        self.assertEqual(transition(self.store, 1, lambda s: s.begin("write", 1)), recovered)
        self.assertEqual(self.store.token, 1)

if __name__ == "__main__":
    unittest.main()
