import unittest
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier, Lock
from urllib.error import HTTPError
from agent_github_backend import GitHubBackend


class FakeGit:
    def __init__(self):
        self.head = "root"
        self.parents = {}
        self.lock = Lock()
        self.barrier = Barrier(2)

    def request(self, method, path, body=None):
        if method == "GET" and "/git/ref/" in path:
            return {"object": {"sha": self.head}}
        if method == "GET" and "/git/commits/" in path:
            return {"tree": {"sha": "tree"}}
        if method == "POST" and path == "/git/trees":
            return {"sha": body["tree"][0]["content"]}
        if method == "POST" and path == "/git/commits":
            with self.lock:
                child = body["tree"]
                self.parents[child] = body["parents"][0]
            return {"sha": child}
        if method == "PATCH":
            assert body["force"] is False
            self.barrier.wait(timeout=5)
            with self.lock:
                if self.parents[body["sha"]] != self.head:
                    raise HTTPError(path, 422, "not fast forward", {}, None)
                self.head = body["sha"]
            return {}
        raise AssertionError((method, path))


class BackendTests(unittest.TestCase):
    def test_competing_children_only_one_advances(self):
        git = FakeGit()
        backend = GitHubBackend("owner/repo", "engineering/ledger/test",
                                "unused", request=git.request)
        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(lambda raw: backend.compare_and_swap("root", raw),
                                    ["child-a", "child-b"]))
        self.assertEqual(sum(results), 1)
        self.assertIn(git.head, ("child-a", "child-b"))
        self.assertFalse(backend.compare_and_swap("root", "stale"))

    def test_main_not_allowed(self):
        with self.assertRaises(ValueError):
            GitHubBackend("owner/repo", "main", "unused")


if __name__ == "__main__":
    unittest.main()
