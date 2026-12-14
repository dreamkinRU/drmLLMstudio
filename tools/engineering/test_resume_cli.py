import unittest
from unittest.mock import patch, Mock
from resume_cli import main
from resume_cycle import Cycle

class CliTests(unittest.TestCase):
    def test_queue_dispatch(self):
        args = ["resume_cli","--repository","a/b","--branch","engineering/test",
                "--queue-path","queue.json","--owner","agent"]
        with patch("sys.argv",args), patch("resume_cli.GitHubBackend") as backend, \
             patch("resume_cli.RemoteEvidence"), \
             patch("resume_cycle.reservation_cycle",return_value=Cycle("READY",1,"next",0)) as cycle, \
             patch("resume_dispatch.dispatch",return_value=Cycle("RESERVED",1,"next")) as dispatch:
            self.assertEqual(main(),0)
            self.assertEqual(backend.call_count,2)
            cycle.assert_called_once()
            dispatch.assert_called_once()
    def test_same_file_rejected(self):
        with patch("sys.argv",["resume_cli","--repository","a/b","--branch","test",
                               "--queue-path","agent-checkpoint.json","--owner","agent"]):
            with self.assertRaises(SystemExit):
                main()
