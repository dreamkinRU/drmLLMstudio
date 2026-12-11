import json
import unittest
from agent_cas_ledger import CasLedger, Conflict


class MemoryBackend:
    def __init__(self):
        self.revision = 0
        self.raw = json.dumps({"schema": 1, "leases": {}, "publications": {}})
        self.reject = False

    def read(self):
        return self.revision, self.raw

    def compare_and_swap(self, revision, raw):
        if self.reject or revision != self.revision:
            return False
        self.raw = raw
        self.revision += 1
        return True


class CasTests(unittest.TestCase):
    def test_conflict_does_not_mutate_state(self):
        backend = MemoryBackend()
        ledger = CasLedger(backend)
        before = backend.read()
        backend.reject = True
        with self.assertRaises(Conflict):
            ledger.acquire("pr/155", "a", 0, 10)
        self.assertEqual(backend.read(), before)

    def test_stale_publication_rejected(self):
        backend = MemoryBackend()
        a, b = CasLedger(backend), CasLedger(backend)
        old = a.acquire("pr/155", "a", 0, 10)
        new = b.acquire("pr/155", "b", 10, 10)
        before = backend.read()
        with self.assertRaises(ValueError):
            a.record_publication("pr/155", "a", old.fence, 11, "a" * 40)
        self.assertEqual(backend.read(), before)
        b.record_publication("pr/155", "b", new.fence, 11, "b" * 40)
        self.assertEqual(json.loads(backend.raw)["publications"]["pr/155"]["fence"], new.fence)


if __name__ == "__main__":
    unittest.main()
