import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from agent_resume import Checkpoint
from resume_evidence import Intent
from resume_journal import Journal, persist

class ConcurrentTests(unittest.TestCase):
    def test_only_one_writer_wins(self):
        class Backend:
            def __init__(self):
                self.raw = Journal(Checkpoint(150,"a"*40)).encode()
                self.token = 0
                self.lock = threading.Lock()
                self.barrier = threading.Barrier(2)
            def read(self):
                with self.lock:
                    snapshot = self.raw, self.token
                self.barrier.wait(timeout=5)
                return snapshot
            def cas(self, token, raw):
                with self.lock:
                    if token != self.token:
                        raise RuntimeError("CAS conflict")
                    self.raw, self.token = raw, self.token+1
        backend = Backend()
        def writer(op):
            intent = Intent(op,"target","a"*40,"verify","next")
            try:
                persist(backend,0,lambda j:j.begin(intent,0))
                return "won"
            except RuntimeError as e:
                if str(e) != "CAS conflict":
                    raise
                return "lost"
        with ThreadPoolExecutor(max_workers=2) as pool:
            self.assertCountEqual(list(pool.map(writer,["one","two"])),["won","lost"])
        self.assertEqual(backend.token,1)
        self.assertIn(Journal.decode(backend.raw).checkpoint.pending,("one","two"))
