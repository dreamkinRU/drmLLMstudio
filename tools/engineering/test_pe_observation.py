import struct
import unittest
from pe_observation import observe


def fixture():
    b = bytearray(512)
    b[:2] = b"MZ"
    struct.pack_into("<I", b, 60, 64)
    b[64:68] = b"PE\0\0"
    struct.pack_into("<HHIIIHH", b, 68, 0x8664, 1, 123, 0, 0, 112, 2)
    struct.pack_into("<HBB", b, 88, 0x20b, 14, 1)
    struct.pack_into("<8sIIII", b, 200, b".text", 4, 4096, 4, 256)
    b[256:260] = b"code"
    return b


class ObservationTests(unittest.TestCase):
    def test_timestamp_change(self):
        b = fixture()
        a = observe(b)
        struct.pack_into("<I", b, 72, 456)
        c = observe(b)
        self.assertNotEqual(a["sha256"], c["sha256"])
        self.assertEqual(a["sections"], c["sections"])
        self.assertNotEqual(a["timestamp"], c["timestamp"])

    def test_section_change(self):
        b = fixture()
        a = observe(b)
        b[256] ^= 1
        self.assertNotEqual(a["sections"], observe(b)["sections"])

    def test_truncated(self):
        for size in (0, 63, 90, 239, 259):
            with self.subTest(size=size), self.assertRaises(ValueError):
                observe(fixture()[:size])

    def test_invalid_extent(self):
        b = fixture()
        struct.pack_into("<I", b, 220, 511)
        with self.assertRaises(ValueError):
            observe(b)


if __name__ == "__main__":
    unittest.main()
