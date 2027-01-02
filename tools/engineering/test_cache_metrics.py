import unittest
from collections import Counter

from tools.engineering.cache_metrics import parse

SAMPLE = """
noise line
CACHE_METRIC runner_image=windows-2025 sha=abc ref=refs/heads/main event=push
CACHE_METRIC npm_download hit=true matched_key=true
CACHE_METRIC cargo_download hit=false matched_key=false
CACHE_METRIC core_target hit=true matched_key=drm-private-v1-core-1.85.0-windows-2025-refs/heads/main-abc
CACHE_METRIC core_main_target hit=false
CACHE_METRIC npm_download hit=true matched_key=false
"""


class ParseTest(unittest.TestCase):
    def test_hit_miss_counted_per_component(self):
        stats = parse(SAMPLE)
        self.assertEqual(stats["npm_download"], Counter({"hit": 2}))
        self.assertEqual(stats["cargo_download"], Counter({"miss": 1}))
        self.assertEqual(stats["core_target"], Counter({"hit": 1}))
        self.assertEqual(stats["core_main_target"], Counter({"miss": 1}))
        # runner_image has no hit= field: counted as miss bucket only if hit regex absent
        self.assertEqual(stats["runner_image"], Counter({"miss": 1}))

    def test_empty(self):
        self.assertEqual(parse("nothing here"), {})


if __name__ == "__main__":
    unittest.main()
