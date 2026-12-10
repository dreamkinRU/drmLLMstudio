import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Barrier
from agent_lease_store import Ledger

class ConcurrentTests(unittest.TestCase):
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
