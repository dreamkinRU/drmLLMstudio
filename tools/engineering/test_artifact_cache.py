import tempfile
import unittest
from artifact_cache import ArtifactCache

class ArtifactCacheTests(unittest.TestCase):
    def test_roundtrip_and_isolation(self):
        with tempfile.TemporaryDirectory() as root:
            cache=ArtifactCache(root)
            key="a"*64
            digest=cache.publish(key,{"build.bin":b"artifact"})
            self.assertEqual(cache.restore(digest,key),{"build.bin":b"artifact"})
            with self.assertRaises(ValueError):
                cache.restore(digest,"b"*64)
            with self.assertRaises(ValueError):
                cache.publish(key,{"../escape":b"x"})
            blob=cache.store.put(b"artifact")
            (cache.store.root/blob).write_bytes(b"corrupt")
            with self.assertRaises(ValueError):
                cache.restore(digest,key)
