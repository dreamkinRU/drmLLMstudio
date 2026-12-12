import base64
import unittest
from unittest.mock import patch
from resume_github import GitHubBackend

class GitHubTests(unittest.TestCase):
    def setUp(self):
        self.backend = GitHubBackend("owner/repo", "checkpoint", "state.json", "test-token")

    def test_read(self):
        with patch.object(self.backend, "_request", return_value={
            "type": "file", "encoding": "base64", "sha": "a" * 40,
            "content": base64.b64encode(b"state").decode()
        }) as request:
            self.assertEqual(self.backend.read(), ("state", "a" * 40))
            self.assertIn("ref=checkpoint", request.call_args.args[1])

    def test_cas(self):
        with patch.object(self.backend, "_request") as request:
            self.backend.cas("a" * 40, "new")
            method, _, payload = request.call_args.args
            self.assertEqual(method, "PUT")
            self.assertEqual(payload["sha"], "a" * 40)
            self.assertEqual(payload["branch"], "checkpoint")
            self.assertEqual(base64.b64decode(payload["content"]), b"new")

    def test_no_retry(self):
        with patch.object(self.backend, "_request", side_effect=TimeoutError) as request:
            with self.assertRaises(TimeoutError):
                self.backend.cas("a" * 40, "new")
            request.assert_called_once()

    def test_main_rejected(self):
        with self.assertRaises(ValueError):
            GitHubBackend("owner/repo", "main", "state.json", "test-token")

    def test_queue_bytes_cas(self):
        with patch.object(self.backend, "_request") as request:
            self.backend.cas("a" * 40, b'{"version":2}')
            self.assertEqual(base64.b64decode(request.call_args.args[2]["content"]), b'{"version":2}')
