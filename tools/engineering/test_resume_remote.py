import unittest
from unittest.mock import Mock
from resume_remote import RemoteEvidence
from resume_evidence import Intent

class RemoteTests(unittest.TestCase):
    def setUp(self):
        self.backend = Mock()
        self.backend.url = "https://api.github.com/repos/a/b/contents/state"
        self.remote = RemoteEvidence(self.backend, "a/b")

    def test_single_file(self):
        self.backend._request.return_value = {"files":[{"filename":"x"}]}
        self.assertTrue(self.remote.commit("a"*40)["files_complete"])

    def test_multiple_files(self):
        self.backend._request.return_value = {"files":[{},{}]}
        self.assertFalse(self.remote.commit("a"*40)["files_complete"])

    def test_unknown_operation(self):
        i = Intent("op","target","a"*40,"unknown","next")
        self.assertIsNone(self.remote.verify(i))
        self.backend._request.assert_not_called()

    def test_repository_mismatch(self):
        with self.assertRaises(ValueError):
            RemoteEvidence(self.backend, "a/c")

    def test_transport_failure(self):
        self.backend._request.side_effect = TimeoutError()
        with self.assertRaises(TimeoutError):
            self.remote.head("feature")
