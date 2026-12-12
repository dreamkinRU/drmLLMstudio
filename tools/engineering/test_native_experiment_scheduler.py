"""Fail-closed schedule regression: native Windows experiments must be opt-in."""
from pathlib import Path
import re
import unittest

from ci_evidence import REQUIRED_GATES

ROOT = Path(__file__).resolve().parents[2]
PATHS = (
    ".github/workflows/engineering-native-dependency-experiment.yml",
    ".github/workflows/engineering-native-abi-manifest.yml",
)
EXPECTED_GATES = {
    446371515: "desktop",
    447353115: "telemetry",
    450190178: "ci-evidence",
    446325631: "sandbox-compat",
    447504076: "main-smoke",
    446412370: "shared-environment",
    446306503: "core",
    446396933: "native",
    446427159: "vulkan",
}


def validate_dispatch_only(source, path):
    lines = source.splitlines()
    if lines.count("on:") != 1:
        raise ValueError(f"{path}: missing or duplicate top-level on")
    idx = lines.index("on:")
    events, section = [], []
    for line in lines[idx + 1:]:
        if line and not line.startswith((" ", "\t", "#")):
            break
        section.append(line)
        match = re.fullmatch(r"  ([A-Za-z_]+):(?:\s*#.*)?", line)
        if match:
            events.append(match.group(1))
    if events != ["workflow_dispatch", "workflow_call"]:
        raise ValueError(f"{path}: unsafe automatic native workflow triggers: {events}")
    content = "\n".join(section)
    for required in ("    inputs:", "      candidate_sha:", "        required: true",
                     "        type: string"):
        if content.count(required) != 2:
            raise ValueError(f"{path}: both dispatch and reusable call must demand SHA: {required}")
    if source.count("if: github.event_name == 'workflow_dispatch'") != (
            2 if path.endswith("engineering-native-abi-manifest.yml") else 1):
        raise ValueError(f"{path}: expensive jobs must reject automatic callers")
    if "github.event.pull_request.head.sha" in source:
        raise ValueError(f"{path}: unbound pull_request SHA in manual workflow")
    checkouts = source.count("uses: actions/checkout@")
    if not checkouts or source.count("ref: ${{ inputs.candidate_sha }}") != checkouts:
        raise ValueError(f"{path}: every checkout must pin the explicit SHA")
    if "CANDIDATE_SHA: ${{ inputs.candidate_sha }}" not in source:
        raise ValueError(f"{path}: manual source SHA not bound")
    explicit_check = "if ($env:EXPECTED_SHA -cnotmatch '^[0-9a-f]{40}$') { throw 'Invalid explicit candidate SHA' }"
    if source.count(explicit_check) != 1:
        raise ValueError(f"{path}: pre-checkout SHA validation malformed")
    if path.endswith("engineering-native-abi-manifest.yml") and (
            '"$CANDIDATE_SHA" =~ ^[0-9a-f]{40}$' not in source):
        raise ValueError(f"{path}: ABI unit SHA validation absent")
    if "git rev-parse HEAD" not in source:
        raise ValueError(f"{path}: checkout identity not checked")
    if source.count("persist-credentials: false") != checkouts:
        raise ValueError(f"{path}: checkout credentials persisted")
    for guard in ("GGML_CCACHE: 'OFF'", "GGML_NATIVE: 'OFF'",
                  "LLAMA_BUILD_SHARED_LIBS: '0'"):
        if guard not in source:
            raise ValueError(f"{path}: guard removed: {guard}")
    if "actions/cache/save" in source:
        raise ValueError(f"{path}: forbidden compiled cache persistence")
    if "upload-artifact" not in source:
        raise ValueError(f"{path}: evidence artifact removed")
    return True


class NativeExperimentSchedulerPolicyTests(unittest.TestCase):
    def test_expensive_windows_experiments_are_dispatch_only(self):
        for path in PATHS:
            with self.subTest(path=path):
                self.assertTrue(validate_dispatch_only(
                    (ROOT / path).read_text(encoding="utf-8"), path))

    def test_required_nine_gates_remain_exactly_unchanged(self):
        self.assertEqual(REQUIRED_GATES, EXPECTED_GATES)

    def test_reject_automatic_pr_and_push_triggers(self):
        source = (ROOT / PATHS[0]).read_text(encoding="utf-8")
        for extra in ("  pull_request:\n", "  push:\n", "  schedule:\n"):
            with self.subTest(event=extra.strip()), self.assertRaisesRegex(
                    ValueError, "unsafe automatic"):
                validate_dispatch_only(source.replace(
                    "  workflow_dispatch:\n", extra + "  workflow_dispatch:\n", 1), PATHS[0])

    def test_bridge_has_cheap_fail_closed_provenance_gate(self):
        source = (ROOT / ".github/workflows/engineering-ab-cache.yml").read_text(
            encoding="utf-8")
        for marker in (
            "default: probe",
            "  dispatch_probe:",
            "Refuse unsafe dispatch BEFORE checkout",
            "GITHUB_WORKFLOW_SHA",
            "GITHUB_WORKFLOW_REF",
            "GITHUB_SHA",
            "native_dispatch_probe.py",
            "needs: dispatch_probe",
            "needs.dispatch_probe.outputs.authorized == 'true'",
            "inputs.experiment == 'cold-warm'",
            "inputs.experiment == 'abi'",
            "inputs.experiment == 'ab-cache'",
            "uses: ./.github/workflows/engineering-native-dependency-experiment.yml",
            "uses: ./.github/workflows/engineering-native-abi-manifest.yml",
        ):
            with self.subTest(marker=marker):
                self.assertIn(marker, source)
        self.assertNotIn("secrets: inherit", source)
        self.assertNotIn("pull_request:", source)

    def test_reject_removed_reusable_provenance_guard(self):
        source = (ROOT / PATHS[0]).read_text(encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "expensive jobs"):
            validate_dispatch_only(source.replace(
                "if: github.event_name == 'workflow_dispatch'", "if: true"), PATHS[0])

    def test_reject_missing_sha_and_cache_guard(self):
        source = (ROOT / PATHS[1]).read_text(encoding="utf-8")
        for old, new in (("        required: true", "        required: false"),
                         ("ref: ${{ inputs.candidate_sha }}", "ref: main"),
                         ("GGML_CCACHE: 'OFF'", "GGML_CCACHE: 'ON'"),
                         ("persist-credentials: false", "persist-credentials: true")):
            with self.subTest(change=old), self.assertRaises(ValueError):
                validate_dispatch_only(source.replace(old, new), PATHS[1])


if __name__ == "__main__":
    unittest.main()
