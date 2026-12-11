import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor, ProcessPoolExecutor
from multiprocessing import get_context
from pathlib import Path
from threading import Barrier
from agent_lease_store import Ledger

def attempt_process(args):
    path, owner = args
    try:
        return Ledger(path).acquire("pr/154", owner, 100, 30)
    except ValueError:
        return None


class ConcurrentTests(unittest.TestCase):
    def test_process_single_winner_and_stale_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "leases.db"
            ledger = Ledger(path)
            with ProcessPoolExecutor(max_workers=4, mp_context=get_context("spawn")) as pool:
                results = list(pool.map(attempt_process, [(path, str(i)) for i in range(8)]))
            winners = [r for r in results if r is not None]
            self.assertEqual(len(winners), 1)
            old = winners[0]
            new = ledger.acquire("pr/154", "next", 130, 30)
            self.assertEqual(new.fence, old.fence + 1)
            with self.assertRaises(ValueError):
                ledger.release("pr/154", old.owner, old.fence, 131)
            self.assertEqual(ledger.renew("pr/154", "next", new.fence, 131, 30).fence, new.fence)

    def test_single_winner(self):
        with tempfile.TemporaryDirectory() as tmp:
            ledger = Ledger(Path(tmp) / "leases.db")
            barrier = Barrier(8)
            def attempt(i):
                barrier.wait(timeout=10)
                try:
                    return ledger.acquire("pr/154", str(i), 100, 30)
                except ValueError:
                    return None
            with ThreadPoolExecutor(max_workers=8) as pool:
                results = list(pool.map(attempt, range(8)))
            self.assertEqual(sum(r is not None for r in results), 1)
            self.assertEqual(ledger.acquire("pr/155", "other", 100, 30).fence, 1)
            self.assertEqual(ledger.acquire("pr/154", "next", 130, 30).fence, 2)

if __name__ == "__main__":
    unittest.main()
