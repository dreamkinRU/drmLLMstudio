"""Guard the common Final PR trigger contract without external dependencies."""
import fnmatch
from pathlib import Path
import re
import unittest

from ci_evidence import REQUIRED_GATES

ROOT = Path(__file__).resolve().parents[2] / ".github" / "workflows"
GATES = {
    "desktop": "desktop-candidate",
    "telemetry": "engineering-telemetry",
    "ci-evidence": "engineering-ci-evidence",
    "sandbox-compat": "sandbox-compat",
    "main-smoke": "engineering-main-smoke",
    "shared-environment": "cache-warm",
    "core": "core-candidate",
    "native": "llama-native",
    "vulkan": "vulkan-candidate",
}


def pr_filters(name):
    source = (ROOT / (name + ".yml")).read_text(encoding="utf-8")
    match = re.search(r"^  pull_request:\n((?:    [^\n]*\n|      [^\n]*\n)*)", source, re.M)
    if not match:
        raise AssertionError("Missing pull_request: " + name)
    block = match.group(1)
    paths = re.search(r"^    paths: (\[.*\])$", block, re.M)
    if paths:
        patterns = re.findall(r"'([^']+)'", paths.group(1))
    else:
        patterns = re.findall(r"^      - '([^']+)'$", block, re.M)
    branches = re.search(r"^    branches: \[(.*)\]$", block, re.M)
    if branches and branches.group(1) != "main":
        raise AssertionError("Unexpected branch filter: " + name)
    if not patterns or any(p.startswith("!") for p in patterns) or "paths-ignore:" in block or "types:" in block:
        raise AssertionError("Unsupported trigger syntax: " + name)
    return patterns, bool(branches)


class FinalTriggerContractTests(unittest.TestCase):
    def test_all_required_gates_cover_final_paths(self):
        self.assertEqual(set(GATES), set(REQUIRED_GATES.values()))
        final_paths, main_only = pr_filters("engineering-ci-final")
        self.assertTrue(main_only)
        self.assertEqual(set(final_paths), {
            "tools/engineering/**",
            ".github/workflows/engineering-ci-evidence.yml",
            ".github/workflows/engineering-ci-final.yml",
        })
        for gate in GATES.values():
            patterns, _ = pr_filters(gate)
            for path in final_paths:
                with self.subTest(gate=gate, path=path):
                    # Only allow exact glob coverage or a literal path matched by a glob.
                    self.assertTrue(path in patterns or (
                        "*" not in path and any(fnmatch.fnmatchcase(path, p) for p in patterns)))

    def test_final_cancels_only_same_pr(self):
        source = (ROOT / "engineering-ci-final.yml").read_text(encoding="utf-8")
        self.assertIn("concurrency:\n  group: engineering-ci-final-pr-${{ github.event.pull_request.number }}\n  cancel-in-progress: true\n", source)
