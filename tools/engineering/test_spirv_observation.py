import struct
import unittest
from test_pe_observation import fixture
from spirv_observation import scan

class SpirvTests(unittest.TestCase):
    def test_candidate(self):
        b = fixture()
        words = [0x07230203, 0x10000, 0, 10, 0, 0x3000e, 0, 1, 0x4000f, 5, 1, 0, 0x10038]
        payload = struct.pack("<13I", *words)
        struct.pack_into("<I", b, 216, len(payload))
        b[256:256+len(payload)] = payload
        self.assertEqual(scan(b)["candidate_bytes"], len(payload))
    def test_no_candidate(self):
        self.assertEqual(scan(fixture())["candidate_bytes"], 0)
