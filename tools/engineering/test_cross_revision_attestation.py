import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

from cross_revision_attestation import (
    BRANCH, CASES, REPO, WORKFLOW_ID, compare_revisions,
    decode_evidence, hash_bytes, quarantined_evidence_restore,
    validate_artifact_metadata, validate_job, validate_run,
)


class CrossRevisionAttestationTests(unittest.TestCase):
    def setUp(self):
        self.case = CASES[0]
        self.run = {"id": self.case["run"], "workflow_id": WORKFLOW_ID,
                    "head_sha": self.case["sha"], "head_branch": BRANCH,
                    "event": "pull_request", "run_attempt": 1,
                    "status": "completed", "conclusion": "success",
                    "repository": {"full_name": REPO},
                    "head_repository": {"full_name": REPO}}
        self.jobs = [{"id": self.case["jobs"][mode], "run_id": self.case["run"],
                      "name": "Native cold/warm (" + mode + ")",
                      "workflow_name": "Experimental native dependency cold-warm quarantine",
                      "head_sha": self.case["sha"], "status": "completed",
                      "conclusion": "success"} for mode in ("cpu", "vulkan")]

    def evidence(self, mode="cpu"):
        q = {"integrity_checked": True, "same_run_provenance_checked": True,
             "quarantine_only": True, "provenance_trusted": False,
             "execution_authorized": False, "restore_authorized": False,
             "production_restore_authorized": False, "verified_files": 4}
        cold = {"test_counts": [2, 0]} if mode == "cpu" else {
            "binary_sha256": "a" * 64, "gpu_executed": False}
        return {"schema": 1, "status": "SAME_SHA_QUARANTINE_ONLY",
                "source_sha": self.case["sha"], "run_id": str(self.case["run"]),
                "run_attempt": "1", "mode": mode,
                "identity": {"schema": 1, "source_sha": self.case["sha"],
                             "mode": mode, "cache_authorized": False,
                             "compatibility_sha256": "c" * 64},
                "build_rs_sha256": "b" * 64,
                "production_cache_authorized": False,
                "cross_revision_reuse_proven": False,
                "differential": {"status": "SAME_SHA_DIFFERENTIAL_PASS",
                                 "cache_authorized": False},
                "quarantine": q, "cold": cold, "warm": dict(cold)}

    def pack(self, mode="cpu", payload=None, name=None):
        payload = self.evidence(mode) if payload is None else payload
        bio = io.BytesIO()
        with zipfile.ZipFile(bio, "w", zipfile.ZIP_STORED) as z:
            z.writestr(name or "native-dependency-" + mode + ".json",
                       json.dumps(payload))
        data = bio.getvalue()
        return data, {"name": "isolated-native-dependency-" + mode,
                      "id": self.case["artifacts"][mode],
                      "expired": False, "size_in_bytes": len(data),
                      "digest": "sha256:" + hash_bytes(data),
                      "workflow_run": {"id": self.case["run"],
                                       "head_sha": self.case["sha"],
                                       "head_branch": BRANCH,
                                       "repository_id": 1488937905,
                                       "head_repository_id": 1488937905}}

    def test_api_run_and_full_job_inventory(self):
        validate_run(self.run, self.case)
        validate_job(self.jobs, self.case, "cpu")
        for k, v in (("workflow_id", 1), ("head_sha", "d" * 40),
                     ("run_attempt", 2), ("conclusion", "failure"),
                     ("head_branch", "main")):
            with self.subTest(field=k), self.assertRaises(ValueError):
                validate_run({**self.run, k: v}, self.case)
        with self.assertRaisesRegex(ValueError, "forked"):
            validate_run({**self.run, "head_repository": {"full_name": "other/fork"}},
                         self.case)
        with self.assertRaisesRegex(ValueError, "inventory"):
            validate_job(self.jobs[:1], self.case, "cpu")
        with self.assertRaisesRegex(ValueError, "job SHA"):
            validate_job([{**self.jobs[0], "head_sha": "d" * 40}, self.jobs[1]],
                         self.case, "cpu")

    def test_real_json_zip_binding_and_quarantine(self):
        data, meta = self.pack()
        validate_artifact_metadata([meta, self.pack("vulkan")[1]], self.case, "cpu")
        obj = decode_evidence(data, meta, self.case, "cpu")
        self.assertFalse(obj["production_cache_authorized"])
        with tempfile.TemporaryDirectory() as d:
            result = quarantined_evidence_restore(data, "cpu", Path(d) / "quarantine")
            self.assertTrue(result["evidence_restored_to_quarantine"])
            self.assertFalse(result["compiled_bytes_restored"])
            with self.assertRaisesRegex(ValueError, "non-fresh"):
                quarantined_evidence_restore(data, "cpu", Path(d) / "quarantine")
            with self.assertRaisesRegex(ValueError, "Cargo destination"):
                quarantined_evidence_restore(data, "cpu", Path(d) / "target")

    def test_digest_artifact_sha_and_source_replay(self):
        data, meta = self.pack()
        with self.assertRaisesRegex(ValueError, "ZIP SHA256"):
            decode_evidence(data + b"corrupt", {**meta, "size_in_bytes": len(data) + 7},
                            self.case, "cpu")
        with self.assertRaisesRegex(ValueError, "artifact run"):
            validate_artifact_metadata([{**meta, "workflow_run": {**meta["workflow_run"],
                                                "id": 88}}, self.pack("vulkan")[1]],
                                       self.case, "cpu")
        bad = self.evidence()
        bad["source_sha"] = "d" * 40
        forged, forged_meta = self.pack(payload=bad)
        with self.assertRaisesRegex(ValueError, "binding"):
            decode_evidence(forged, forged_meta, self.case, "cpu")
        with self.assertRaisesRegex(ValueError, "artifact ID"):
            validate_artifact_metadata([{**meta, "id": 99}, self.pack("vulkan")[1]],
                                       self.case, "cpu")

    def test_reject_binary_payload_and_self_claimed_trust(self):
        data, meta = self.pack(name="payload.exe")
        with self.assertRaisesRegex(ValueError, "unexpected evidence ZIP"):
            decode_evidence(data, meta, self.case, "cpu")
        bad = self.evidence()
        bad["quarantine"]["provenance_trusted"] = True
        altered, altered_meta = self.pack(payload=bad)
        with self.assertRaisesRegex(ValueError, "provenance flags"):
            decode_evidence(altered, altered_meta, self.case, "cpu")
        bad["quarantine"]["provenance_trusted"] = False
        bad["production_cache_authorized"] = True
        altered, altered_meta = self.pack(payload=bad)
        with self.assertRaisesRegex(ValueError, "approval"):
            decode_evidence(altered, altered_meta, self.case, "cpu")

    def test_two_commits_equal_inputs_never_grants_restore(self):
        source = self.evidence("vulkan")
        candidate = dict(source, source_sha=CASES[1]["sha"],
                         identity=dict(source["identity"], source_sha=CASES[1]["sha"]))
        candidate["cold"] = {"binary_sha256": "d" * 64, "gpu_executed": False}
        result = compare_revisions(source, candidate, "vulkan")
        self.assertEqual(result["binary_observation"], "DIFFERENT_LINKED_BYTES")
        self.assertFalse(result["cross_revision_compiled_restore_authorized"])
        self.assertFalse(result["source_compiler_attestation_signature_verified"])
        self.assertFalse(result["full_abi_equivalence_verified"])
        with self.assertRaisesRegex(ValueError, "ABI input"):
            compare_revisions(source, {**candidate, "identity": {
                **candidate["identity"], "compatibility_sha256": "e" * 64}}, "vulkan")
        with self.assertRaisesRegex(ValueError, "requires independent"):
            compare_revisions(source, source, "vulkan")


if __name__ == "__main__":
    unittest.main()
