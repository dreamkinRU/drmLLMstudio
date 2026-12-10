import json
import unittest
from unittest.mock import Mock
from resume_queue import decode_queue, read_queue

def row(i,deps=(),resources=("core",)):
    return {"id":i,"dependencies":list(deps),"resources":list(resources)}

def raw(*rows):
    return json.dumps({"version":1,"tasks":list(rows)}).encode()

class QueueTests(unittest.TestCase):
    def test_read(self):
        backend=Mock()
        backend.read.return_value=(raw(row(1),row(2,[1])),"token")
        tasks,token=read_queue(backend)
        self.assertEqual([t.id for t in tasks],[1,2])
        self.assertEqual(token,"token")
    def test_cycle(self):
        with self.assertRaises(ValueError):
            decode_queue(raw(row(1,[2]),row(2,[1])))
    def test_duplicate(self):
        with self.assertRaises(ValueError):
            decode_queue(raw(row(1),row(1)))
    def test_invalid_path(self):
        with self.assertRaises(ValueError):
            decode_queue(raw(row(1,resources=["../core"])))
    def test_external_dependency(self):
        self.assertEqual(decode_queue(raw(row(1,[99])))[0].dependencies,frozenset({99}))
