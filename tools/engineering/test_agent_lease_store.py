import inspect
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor, ProcessPoolExecutor
from multiprocessing import get_context
from pathlib import Path
from threading import Barrier
from agent_lease_store import Ledger

def attempt_process(args):
    path, owner, now = args
    try:
        return Ledger(path, clock=lambda: now).acquire("pr/154", owner, 30)
    except ValueError:
        return None


class ConcurrentTests(unittest.TestCase):
    def test_process_single_winner_and_stale_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "leases.db"
            now = [100]
            ledger = Ledger(path, clock=lambda: now[0])
            with ProcessPoolExecutor(max_workers=4, mp_context=get_context("spawn")) as pool:
                results = list(pool.map(attempt_process, [(path, str(i), 100) for i in range(8)]))
            winners = [r for r in results if r is not None]
            self.assertEqual(len(winners), 1)
            old = winners[0]
            now[0] = 130
            new = ledger.acquire("pr/154", "next", 30)
            self.assertEqual(new.fence, old.fence + 1)
            now[0] = 131
            with self.assertRaises(ValueError):
                ledger.release("pr/154", old.owner, old.fence)
            self.assertEqual(ledger.renew("pr/154", "next", new.fence, 30).fence, new.fence)

    def test_single_winner(self):
        with tempfile.TemporaryDirectory() as tmp:
            now = [100]
            ledger = Ledger(Path(tmp) / "leases.db", clock=lambda: now[0])
            barrier = Barrier(8)
            def attempt(i):
                barrier.wait(timeout=10)
                try:
                    return ledger.acquire("pr/154", str(i), 30)
                except ValueError:
                    return None
            with ThreadPoolExecutor(max_workers=8) as pool:
                results = list(pool.map(attempt, range(8)))
            self.assertEqual(sum(r is not None for r in results), 1)
            self.assertEqual(ledger.acquire("pr/155", "other", 30).fence, 1)
            now[0] = 130
            self.assertEqual(ledger.acquire("pr/154", "next", 30).fence, 2)

    def test_trusted_clock_rejects_expired_renew_and_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            now = [100]
            ledger = Ledger(Path(tmp) / "leases.db", clock=lambda: now[0])
            old = ledger.acquire("pr/155", "old", 30)
            now[0] = 1000
            with self.assertRaises(ValueError):
                ledger.renew("pr/155", old.owner, old.fence, 3600)
            with self.assertRaises(ValueError):
                ledger.release("pr/155", old.owner, old.fence)
            new = ledger.acquire("pr/155", "next", 30)
            self.assertEqual(new.fence, old.fence + 1)
            self.assertEqual(new.expires, 1030)

    def test_public_methods_do_not_accept_caller_clock(self):
        with tempfile.TemporaryDirectory() as tmp:
            ledger = Ledger(Path(tmp) / "leases.db", clock=lambda: 100)
            expected = {
                "acquire": ["key", "owner", "ttl"],
                "renew": ["key", "owner", "fence", "ttl"],
                "release": ["key", "owner", "fence"],
            }
            for name, names in expected.items():
                with self.subTest(method=name):
                    parameters = inspect.signature(getattr(ledger, name)).parameters
                    self.assertEqual(list(parameters), names)

if __name__ == "__main__":
    unittest.main()
