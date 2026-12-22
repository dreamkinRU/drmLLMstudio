import inspect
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
        ledger = CasLedger(backend, clock=lambda: 0)
        before = backend.read()
        backend.reject = True
        with self.assertRaises(Conflict):
            ledger.acquire("pr/155", "a", 10)
        self.assertEqual(backend.read(), before)

    def test_stale_publication_rejected(self):
        backend = MemoryBackend()
        now = [0]
        a = CasLedger(backend, clock=lambda: now[0])
        b = CasLedger(backend, clock=lambda: now[0])
        old = a.acquire("pr/155", "a", 10)
        now[0] = 10
        new = b.acquire("pr/155", "b", 10)
        now[0] = 11
        before = backend.read()
        with self.assertRaises(ValueError):
            a.record_publication("pr/155", "a", old.fence, "a" * 40)
        self.assertEqual(backend.read(), before)
        b.record_publication("pr/155", "b", new.fence, "b" * 40)
        self.assertEqual(json.loads(backend.raw)["publications"]["pr/155"]["fence"], new.fence)

    def test_trusted_clock_rejects_expired_operations(self):
        backend = MemoryBackend()
        now = [100]
        ledger = CasLedger(backend, clock=lambda: now[0])
        old = ledger.acquire("pr/155", "old", 30)
        now[0] = 1000
        before = backend.read()
        operations = (
            lambda: ledger.renew("pr/155", old.owner, old.fence, 3600),
            lambda: ledger.release("pr/155", old.owner, old.fence),
            lambda: ledger.record_publication("pr/155", old.owner, old.fence, "a" * 40),
        )
        for operation in operations:
            with self.subTest(operation=operation):
                with self.assertRaises(ValueError):
                    operation()
                self.assertEqual(backend.read(), before)
        new = ledger.acquire("pr/155", "next", 30)
        self.assertEqual(new.fence, old.fence + 1)
        self.assertEqual(new.expires, 1030)

    def test_publication_fence_rejects_replacement_and_allows_retry(self):
        backend = MemoryBackend()
        now = [0]
        ledger = CasLedger(backend, clock=lambda: now[0])
        old = ledger.acquire("pr/155", "a", 30)
        first, second = "a" * 40, "b" * 40
        ledger.record_publication("pr/155", old.owner, old.fence, first)
        with self.assertRaises(ValueError):
            ledger.record_publication("pr/155", old.owner, old.fence, second)
        self.assertEqual(json.loads(backend.raw)["publications"]["pr/155"]["commit"], first)
        self.assertEqual(
            ledger.record_publication("pr/155", old.owner, old.fence, first), first
        )
        now[0] = 30
        new = ledger.acquire("pr/155", "b", 30)
        ledger.record_publication("pr/155", new.owner, new.fence, second)
        publication = json.loads(backend.raw)["publications"]["pr/155"]
        self.assertEqual(publication, {"owner": "b", "fence": new.fence, "commit": second})

    def test_public_methods_do_not_accept_caller_clock(self):
        ledger = CasLedger(MemoryBackend(), clock=lambda: 0)
        expected = {
            "acquire": ["key", "owner", "ttl"],
            "renew": ["key", "owner", "fence", "ttl"],
            "release": ["key", "owner", "fence"],
            "record_publication": ["key", "owner", "fence", "commit"],
        }
        for name, names in expected.items():
            with self.subTest(method=name):
                parameters = inspect.signature(getattr(ledger, name)).parameters
                self.assertEqual(list(parameters), names)


if __name__ == "__main__":
    unittest.main()
