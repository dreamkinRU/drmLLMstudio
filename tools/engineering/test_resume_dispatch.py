import unittest
from resume_cycle import Cycle
from resume_dispatch import dispatch
from test_resume_claim import Backend

class DispatchTests(unittest.TestCase):
    def test_reserved(self):
        b=Backend()
        d=Cycle("READY",1,"next",0)
        self.assertEqual(dispatch(d,b,"a",set()).status,"RESERVED")
        self.assertEqual(dispatch(d,b,"a",set()).status,"RESERVED")
        self.assertEqual(b.writes,1)
    def test_wait(self):
        b=Backend()
        d=Cycle("WAITING_CI",None,"wait")
        self.assertEqual(dispatch(d,b,"a",set()),d)
        self.assertEqual(b.writes,0)
    def test_stale(self):
        b=Backend()
        d=Cycle("READY",1,"next",0)
        dispatch(d,b,"a",set())
        self.assertEqual(dispatch(d,b,"b",set()).status,"RETRY")
        self.assertEqual(b.writes,1)

    def test_uncommitted_dependency_cannot_be_dispatched(self):
        import json
        from resume_claim import finish
        b = Backend()
        data = json.loads(b.raw)
        data["tasks"][1]["dependencies"] = [1]
        b.raw = json.dumps(data).encode()
        dispatch(Cycle("READY",1,"next",0),b,"a",set())
        d = Cycle("READY",2,"next",1)
        self.assertEqual(dispatch(d,b,"b",{1}).status,"RETRY")
        finish(b,"a",1,"a"*40,{1})
        self.assertEqual(dispatch(Cycle("READY",2,"next",2),b,"b",set()).status,"RESERVED")

    def test_concurrent_dispatch_and_recovery(self):
        import threading
        from concurrent.futures import ThreadPoolExecutor
        class ConcurrentBackend(Backend):
            def __init__(self):
                super().__init__()
                self.lock = threading.Lock()
                self.barrier = threading.Barrier(2)
            def read(self):
                with self.lock:
                    result = self.raw, self.writes
                if self.barrier:
                    self.barrier.wait(timeout=5)
                return result
            def cas(self, token, raw):
                with self.lock:
                    super().cas(token, raw)
        b = ConcurrentBackend()
        d = Cycle("READY",1,"next",0)
        def attempt(owner):
            try:
                return owner, dispatch(d,b,owner,set()).status
            except RuntimeError as exc:
                if str(exc) != "conflict":
                    raise
                return owner, "CONFLICT"
        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(attempt, ["a","b"]))
        b.barrier = None
        self.assertCountEqual([status for _,status in results], ["RESERVED","CONFLICT"])
        winner = next(owner for owner,status in results if status == "RESERVED")
        loser = next(owner for owner,status in results if status == "CONFLICT")
        self.assertEqual(dispatch(d,b,winner,set()).status,"RESERVED")
        self.assertEqual(dispatch(d,b,loser,set()).status,"RETRY")
        self.assertEqual(b.writes,1)

    def test_stale_revision_blocks_new_claim(self):
        from resume_claim import claim, release
        b = Backend()
        d = Cycle("READY",1,"next",0)
        claim(b,"other",set())
        release(b,"other",1,{1})
        self.assertEqual(dispatch(d,b,"a",set(),expected_revision=0).status,"RETRY")
        self.assertEqual(b.writes,2)
        self.assertEqual(dispatch(Cycle("READY",1,"next",2),b,"a",set(),expected_revision=2).status,"RESERVED")

    def test_lost_response_restart_then_finish(self):
        import json
        from resume_complete import complete
        b = Backend()
        d = Cycle("READY",1,"next",0)
        save = b.cas
        def lost(token, raw):
            save(token, raw)
            raise TimeoutError("response lost")
        b.cas = lost
        with self.assertRaises(TimeoutError):
            dispatch(d,b,"a",set(),expected_revision=0)
        b.cas = save
        self.assertEqual(dispatch(d,b,"a",set(),expected_revision=0).status,"RESERVED")
        self.assertEqual(b.writes,1)
        head = "a"*40
        runs = [{"head_sha":head,"name":"tests","id":7,"run_attempt":1,
                 "status":"completed","conclusion":"success"}]
        b.cas = lost
        with self.assertRaises(TimeoutError):
            complete(b,"a",1,head,{"tests"},runs)
        b.cas = save
        self.assertEqual(complete(b,"a",1,head,{"tests"},runs),"VERIFIED")
        self.assertEqual(dispatch(d,b,"b",set()).status,"RETRY")
        self.assertEqual(json.loads(b.raw)["completed"]["1"]["head_sha"],head)
        self.assertEqual(b.writes,2)

    def test_missing_revision_fails_closed(self):
        b = Backend()
        self.assertEqual(dispatch(Cycle("READY",1,"next"),b,"a",set()).status,"RETRY")
        self.assertEqual(b.writes,0)

    def test_authoritative_cycle_dispatch(self):
        from unittest.mock import patch
        from resume_cycle import reservation_cycle
        from resume_recovery import Decision
        b = Backend()
        with patch("resume_cycle.recover",return_value=Decision("READY","next")):
            d = reservation_cycle(None,None,b,set(),{})
        self.assertEqual(d.revision,0)
        self.assertEqual(dispatch(d,b,"a",set()).status,"RESERVED")
