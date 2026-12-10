import tempfile
import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from supervisor_state import Ledger
from process_supervisor import UncertainExecution


class LedgerTests(unittest.TestCase):
    def test_restart_blocks_pending(self):
        with tempfile.TemporaryDirectory() as root:
            first = Ledger(root).begin()
            with self.assertRaises(UncertainExecution):
                Ledger(root).begin()
            Ledger(root).confirm(first)
            self.assertNotEqual(Ledger(root).begin(), first)

    def test_wrong_confirmation(self):
        with tempfile.TemporaryDirectory() as root:
            ledger = Ledger(root)
            ledger.begin()
            with self.assertRaises(UncertainExecution):
                ledger.confirm("wrong")
            with self.assertRaises(UncertainExecution):
                ledger.begin()

    def test_concurrent_admission(self):
        with tempfile.TemporaryDirectory() as root:
            barrier = threading.Barrier(2)
            def attempt():
                barrier.wait()
                try:
                    return Ledger(root).begin()
                except UncertainExecution:
                    return None
            with ThreadPoolExecutor(max_workers=2) as pool:
                results = list(pool.map(lambda _: attempt(), range(2)))
            self.assertEqual(sum(r is not None for r in results), 1)
