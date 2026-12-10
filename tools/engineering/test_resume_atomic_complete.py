"""Atomicity, replay, and stale-CAS regression tests for #150."""
import json
import unittest
from resume_claim import claim, finish
from resume_complete import complete
from test_resume_claim import Backend

HEAD = "a" * 40
NEXT = "b" * 40


def run(sha, conclusion="success"):
    return {"head_sha": sha, "name": "tests", "id": 7,
            "run_attempt": 1, "status": "completed", "conclusion": conclusion}


class AtomicCompletionTests(unittest.TestCase):
    def setUp(self):
        self.backend = Backend()
        claim(self.backend, "agent", set())

    def snapshot(self):
        return json.loads(self.backend.raw)

    def test_completion_and_sha_in_one_cas(self):
        self.assertEqual(complete(self.backend, "agent", 1, HEAD,
                                  {"tests"}, [run(HEAD)]), "VERIFIED")
        self.assertEqual(self.backend.writes, 2)
        state = self.snapshot()
        self.assertEqual(state["version"], 2)
        self.assertNotIn("1", state["claims"])
        self.assertEqual(state["completed"]["1"],
                         {"owner": "agent", "head_sha": HEAD})
        self.assertEqual(claim(self.backend, "other", set()).id, 2)

    def test_matching_replay_requires_no_new_write(self):
        complete(self.backend, "agent", 1, HEAD, {"tests"}, [run(HEAD)])
        self.assertEqual(complete(self.backend, "agent", 1, HEAD,
                                  {"tests"}, [run(HEAD)]), "VERIFIED")
        self.assertEqual(self.backend.writes, 2)

    def test_different_sha_or_owner_cannot_rewrite_completion(self):
        complete(self.backend, "agent", 1, HEAD, {"tests"}, [run(HEAD)])
        with self.assertRaises(ValueError):
            complete(self.backend, "agent", 1, NEXT, {"tests"}, [run(NEXT)])
        with self.assertRaises(ValueError):
            complete(self.backend, "other", 1, HEAD, {"tests"}, [run(HEAD)])
        self.assertEqual(self.backend.writes, 2)

    def test_stale_ci_leaves_claim_unchanged(self):
        self.assertEqual(complete(self.backend, "agent", 1, HEAD,
                                  {"tests"}, [run(NEXT)]), "WAITING_CI")
        self.assertEqual(self.snapshot()["claims"], {"1": "agent"})
        self.assertEqual(self.backend.writes, 1)

    def test_lost_response_reconciles_matching_completion(self):
        previous = self.backend.cas
        def lost(token, raw):
            previous(token, raw)
            raise TimeoutError("reply lost after commit")
        self.backend.cas = lost
        with self.assertRaises(TimeoutError):
            complete(self.backend, "agent", 1, HEAD, {"tests"}, [run(HEAD)])
        self.backend.cas = previous
        self.assertEqual(complete(self.backend, "agent", 1, HEAD,
                                  {"tests"}, [run(HEAD)]), "VERIFIED")
        self.assertEqual(self.backend.writes, 2)

    def test_conflict_does_not_partial_publish(self):
        previous = self.backend.cas
        def conflict(token, raw):
            raise RuntimeError("stale token")
        self.backend.cas = conflict
        with self.assertRaises(RuntimeError):
            complete(self.backend, "agent", 1, HEAD, {"tests"}, [run(HEAD)])
        self.backend.cas = previous
        self.assertEqual(self.backend.writes, 1)
        self.assertEqual(self.snapshot()["claims"], {"1": "agent"})
        self.assertNotIn("completed", self.snapshot())

    def test_corrupt_completed_snapshot_rejected_before_claim(self):
        self.backend.raw = json.dumps({"version": 2, "tasks": self.snapshot()["tasks"],
                          "claims": {"1": "agent"},
                          "completed": {"1": {"owner": "agent", "head_sha": HEAD}}})
        with self.assertRaises(ValueError):
            claim(self.backend, "other", set())

    def test_unowned_completion_rejected(self):
        with self.assertRaises(ValueError):
            finish(self.backend, "other", 1, HEAD, {1})
        self.assertEqual(self.backend.writes, 1)

    def test_real_adapter_accepts_queue_snapshot(self):
        import base64
        from unittest.mock import patch
        from resume_github import GitHubBackend
        remote = GitHubBackend("owner/repo", "checkpoint", "queue.json", "test-token")
        raw = self.backend.raw
        with patch.object(remote, "_request", side_effect=[
            {"type": "file", "encoding": "base64", "sha": "c" * 40,
             "content": base64.b64encode(raw).decode()},
            {}
        ]) as request:
            self.assertEqual(complete(remote, "agent", 1, HEAD, {"tests"}, [run(HEAD)]), "VERIFIED")
            payload = request.call_args.args[2]
            state = json.loads(base64.b64decode(payload["content"]))
            self.assertEqual(payload["sha"], "c" * 40)
            self.assertEqual(state["completed"]["1"]["head_sha"], HEAD)
            self.assertNotIn("1", state["claims"])

    def test_legacy_release_cannot_bypass_v2_completion(self):
        from resume_claim import release
        complete(self.backend, "agent", 1, HEAD, {"tests"}, [run(HEAD)])
        claim(self.backend, "other", set())
        with self.assertRaises(ValueError):
            release(self.backend, "other", 2, {2})
        self.assertEqual(self.snapshot()["claims"], {"2": "other"})

if __name__ == "__main__":
    unittest.main()
