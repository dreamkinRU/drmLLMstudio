import unittest
from cache_ab import require_environment, require_identity, require_unchanged


class CacheABSafetyTests(unittest.TestCase):
    def setUp(self):
        self.sha = "a" * 40
        self.env = {"ImageOS": "Windows", "ImageVersion": "20261207.335.1", "RUNNER_ARCH": "X64",
                    "RUNNER_TEMP": "C:/Temp", "GGML_NATIVE": "OFF", "LLAMA_BUILD_SHARED_LIBS": "0",
                    "CMAKE_BUILD_PARALLEL_LEVEL": "4", "LIBCLANG_PATH": "C:/LLVM", "GGML_CCACHE": "OFF",
                    "CMAKE_GENERATOR": "Ninja", "CL": "/FS", "VULKAN_SDK": "C:/Vulkan"}

    def test_exact_sha_required(self):
        require_identity(self.sha, self.sha)
        for bad in ("b" * 40, self.sha[:12], "", "x" * 40):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                require_identity(self.sha, bad)

    def test_windows_uppercase_environment(self):
        # os.environ is case-insensitive on Windows, but dict(os.environ) is not.
        upper = {key.upper(): value for key, value in self.env.items()}
        require_environment(upper, "cpu")
        require_environment(upper, "vulkan")

    def test_conflicting_image_alias_fails_closed(self):
        from cache_ab import env_value
        both = dict(self.env, IMAGEOS="tampered")
        with self.assertRaisesRegex(ValueError, "Conflicting environment identity"):
            env_value(both, "ImageOS")

    def test_missing_image_rejected(self):
        with self.assertRaisesRegex(ValueError, "ImageVersion"):
            require_environment(dict(self.env, ImageVersion=""), "cpu")

    def test_unexpected_architecture_rejected(self):
        with self.assertRaisesRegex(ValueError, "configuration"):
            require_environment(dict(self.env, RUNNER_ARCH="ARM64"), "cpu")

    def test_native_fallback_rejected(self):
        with self.assertRaisesRegex(ValueError, "configuration"):
            require_environment(dict(self.env, GGML_NATIVE="ON"), "cpu")

    def test_empty_cpu_cmake_generator_rejected(self):
        with self.assertRaisesRegex(ValueError, "CPU CMAKE_GENERATOR"):
            require_environment(dict(self.env, CMAKE_GENERATOR=""), "cpu")
        valid = dict(self.env)
        valid.pop("CMAKE_GENERATOR")
        require_environment(valid, "cpu")

    def test_wrong_vulkan_generator_rejected(self):
        with self.assertRaisesRegex(ValueError, "Vulkan CMAKE_GENERATOR"):
            require_environment(dict(self.env, CMAKE_GENERATOR="Visual Studio"), "vulkan")

    def test_vulkan_ccache_rejected(self):
        with self.assertRaisesRegex(ValueError, "ccache"):
            require_environment(dict(self.env, GGML_CCACHE="ON"), "vulkan")

    def test_incomplete_vulkan_configuration_rejected(self):
        with self.assertRaisesRegex(ValueError, "VULKAN_SDK"):
            require_environment(dict(self.env, VULKAN_SDK=""), "vulkan")

    def test_unchanged_identity_only(self):
        state = {"sha": self.sha, "sources_sha256": "1", "environment": self.env}
        require_unchanged(state, dict(state))
        for key, value in (("sha", "b" * 40), ("sources_sha256", "2"),
                           ("environment", dict(self.env, ImageVersion="tampered"))):
            with self.subTest(key=key), self.assertRaises(ValueError):
                require_unchanged(state, dict(state, **{key: value}))

    def test_explicit_ab_opt_in_contract(self):
        """Reject accidental PR-triggered expensive benchmarks and mutable refs."""
        from pathlib import Path
        workflow = (Path(__file__).resolve().parents[2] /
                    ".github/workflows/engineering-ab-cache.yml").read_text(encoding="utf-8")
        header, jobs = workflow.split("\njobs:\n", 1)
        self.assertIn("workflow_dispatch:", header)
        self.assertNotIn("pull_request:", header)
        self.assertNotIn("push:", header)
        self.assertIn("candidate_sha:", header)
        self.assertIn("required: true", header)
        self.assertIn("permissions:\n  contents: read", header)
        self.assertEqual(jobs.count("Verify explicit checkout"), 2)
        self.assertEqual(jobs.count("git rev-parse HEAD"), 3)
        self.assertEqual(jobs.count("^[0-9a-f]{40}$"), 3)
        self.assertIn("default: probe", header)
        self.assertIn("  dispatch_probe:", jobs)
        self.assertIn("Refuse unsafe dispatch BEFORE checkout", jobs)
        self.assertNotIn("github.event.pull_request.head.sha", jobs)
        self.assertNotIn("github.sha", jobs)
        self.assertIn("ref: ${{ inputs.candidate_sha }}", jobs)
        self.assertIn("name: Native A/B (${{ matrix.mode }})", jobs)
        self.assertIn("Baseline - fresh target", jobs)
        self.assertIn("Optimized - reuse target", jobs)
        self.assertIn("CI-PREFLIGHT (explicit candidate SHA)", jobs)
        self.assertIn("--expected-sha", jobs)
        self.assertEqual(jobs.count("needs.dispatch_probe.outputs.authorized == 'true'"), 4)
        self.assertIn("inputs.experiment == 'ab-cache'", jobs)
        self.assertIn("inputs.experiment == 'cold-warm'", jobs)
        self.assertIn("inputs.experiment == 'abi'", jobs)


if __name__ == "__main__":
    unittest.main()
