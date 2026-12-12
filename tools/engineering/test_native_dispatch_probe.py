"""Negative and positive checks for isolated branch dispatch provenance."""
import unittest
from native_dispatch_probe import BRANCH, REPOSITORY, WORKFLOW_REF, verify

SHA = "1" * 40


def valid():
    return {
        "CANDIDATE_SHA": SHA,
        "GITHUB_EVENT_NAME": "workflow_dispatch",
        "GITHUB_REPOSITORY": REPOSITORY,
        "GITHUB_REF": BRANCH,
        "GITHUB_WORKFLOW_REF": WORKFLOW_REF,
        "GITHUB_SHA": SHA,
        "GITHUB_WORKFLOW_SHA": SHA,
        "EXPERIMENT": "probe",
        "GGML_CCACHE": "OFF",
    }


class NativeDispatchProbeTests(unittest.TestCase):
    def test_exact_probe_passes_without_authorizing_native(self):
        report = verify(valid(), SHA)
        self.assertEqual(report["status"], "PASS")
        self.assertFalse(report["native_execution_authorized"])
        self.assertFalse(report["production_cache_authorized"])

    def test_each_optional_mode_requires_same_provenance(self):
        for mode in ("cold-warm", "abi", "ab-cache"):
            with self.subTest(mode=mode):
                ctx = valid()
                ctx["EXPERIMENT"] = mode
                self.assertTrue(verify(ctx, SHA)["native_execution_authorized"])

    def test_reject_tampered_context_and_cache(self):
        cases = {
            "CANDIDATE_SHA": "A" * 40,
            "GITHUB_EVENT_NAME": "pull_request",
            "GITHUB_REPOSITORY": "other/repo",
            "GITHUB_REF": "refs/heads/main",
            "GITHUB_WORKFLOW_REF": REPOSITORY + "/.github/workflows/engineering-ab-cache.yml@refs/heads/main",
            "GITHUB_SHA": "2" * 40,
            "GITHUB_WORKFLOW_SHA": "2" * 40,
            "EXPERIMENT": "all",
            "GGML_CCACHE": "ON",
        }
        for key, bad in cases.items():
            with self.subTest(key=key):
                ctx = valid()
                ctx[key] = bad
                with self.assertRaises(ValueError):
                    verify(ctx, SHA)

    def test_missing_metadata_fails_closed(self):
        for key in list(valid()):
            with self.subTest(key=key):
                ctx = valid()
                ctx.pop(key)
                if key == "GGML_CCACHE":
                    continue
                with self.assertRaises(ValueError):
                    verify(ctx, SHA)

    def test_source_mismatch_fails(self):
        with self.assertRaisesRegex(ValueError, "source SHA"):
            verify(valid(), "2" * 40)


if __name__ == "__main__":
    unittest.main()
