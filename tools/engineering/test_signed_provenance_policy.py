import json
import unittest
from signed_provenance_policy import (ABI_GAPS, CANDIDATE_RUN, SOURCE_RUN,
    check_verified_signature, make_subject, sha256)

class SignedProvenancePolicyTests(unittest.TestCase):
    def evidence(self):
        observations=[]
        for mode in ("cpu","vulkan"):
            observations.append({
                "mode":mode, "status":"API_BOUND_COMPATIBLE_INPUTS_ONLY",
                "independent_github_api_metadata_checked":True,
                "source_run_id":SOURCE_RUN,"candidate_run_id":CANDIDATE_RUN,
                "source_artifact_sha256":"a"*64,
                "candidate_artifact_sha256":"b"*64,
                "compatibility_sha256":"c"*64,
                "compiled_bytes_transferred":False,
                "compiled_bytes_restored":False,
                "compiled_bytes_executed":False,
                "source_compiler_attestation_signature_verified":False,
                "full_abi_equivalence_verified":False,
                "production_cache_authorized":False,
                "cross_revision_compiled_restore_authorized":False,
                "quarantine":{"evidence_restored_to_quarantine":True,
                              "compiled_bytes_restored":False,
                              "execution_authorized":False},
                "binary_observation":("NO_CROSS_REVISION_BINARY_DIGEST_IN_EVIDENCE"
                    if mode=="cpu" else "DIFFERENT_LINKED_BYTES")
            })
        return {"schema":1,"status":"INDEPENDENT_API_OBSERVATION_NO_NATIVE_RESTORE",
                "source_run":SOURCE_RUN,"candidate_run":CANDIDATE_RUN,
                "source_sha":"a"*40,"candidate_sha":"b"*40,
                "observations":observations,
                "github_api_not_cryptographic_attestation":True,
                "production_cache_authorized":False,
                "cross_revision_compiled_restore_authorized":False}

    def subject(self):
        return make_subject(self.evidence(), current_sha="d"*40,
                            current_run=42,current_attempt=1)

    def cli(self,subject_bytes):
        return [{"verificationResult":{
            "statement":{"predicateType":"https://slsa.dev/provenance/v1",
                         "subject":[{"digest":{"sha256":sha256(subject_bytes)}}]},
            "signature":{"certificate":{"issuer":"issuer-verification-done-by-gh"}},
            "verifiedTimestamps":[{"timestamp":"verified-by-gh"}]}}]

    def test_prepare_is_evidence_only(self):
        x=self.subject()
        self.assertEqual(len(x["missing_abi_proofs"]),len(ABI_GAPS))
        self.assertFalse(x["production_cache_authorized"])
        self.assertFalse(x["signed_native_compiled_bytes"])
        self.assertEqual(x["vulkan_binary"],"DIFFERENT_LINKED_BYTES")
        self.assertFalse(x["protected_binary_builder_verified"])

    def test_reject_source_replay_and_missing_inputs(self):
        d=self.evidence()
        d["source_run"]=99
        with self.assertRaisesRegex(ValueError,"run binding"):
            make_subject(d,current_sha="d"*40,current_run=42,current_attempt=1)
        d=self.evidence()
        d["observations"][0]["source_artifact_sha256"]="oops"
        with self.assertRaisesRegex(ValueError,"digest"):
            make_subject(d,current_sha="d"*40,current_run=42,current_attempt=1)
        d=self.evidence()
        d["observations"][1]["cross_revision_compiled_restore_authorized"]=True
        with self.assertRaisesRegex(ValueError,"policy escalation"):
            make_subject(d,current_sha="d"*40,current_run=42,current_attempt=1)
        with self.assertRaisesRegex(ValueError,"workflow run identity"):
            make_subject(self.evidence(),current_sha="wrong",current_run=42,
                         current_attempt=1)

    def test_cryptographic_result_required_and_subject_digest_bound(self):
        subject=self.subject()
        raw=json.dumps(subject,sort_keys=True).encode()
        good=check_verified_signature(self.cli(raw),subject,raw)
        self.assertEqual(good["status"],"SIGNATURE_VERIFIED_FOR_JSON_EVIDENCE_ONLY")
        self.assertFalse(good["trusted_builder_verified"])
        with self.assertRaisesRegex(ValueError,"cryptographically verified"):
            check_verified_signature([],subject,raw)
        with self.assertRaisesRegex(ValueError,"signed subject digest"):
            check_verified_signature(self.cli(b"different"),subject,raw)
        with self.assertRaisesRegex(ValueError,"signed subject digest"):
            check_verified_signature([{"verificationResult":{
                "statement":{"predicateType":"other",
                  "subject":[{"digest":{"sha256":sha256(raw)}}]},
                "signature":{"certificate":{"a":1}},
                "verifiedTimestamps":[{"x":1}]}}],subject,raw)

    def test_missing_certificate_timestamps_and_privilege_escalation(self):
        subject=self.subject()
        raw=json.dumps(subject,sort_keys=True).encode()
        verified=self.cli(raw)
        verified[0]["verificationResult"]["verifiedTimestamps"]=[]
        with self.assertRaisesRegex(ValueError,"signed subject digest"):
            check_verified_signature(verified,subject,raw)
        verified=self.cli(raw)
        verified[0]["verificationResult"]["signature"]["certificate"]=None
        with self.assertRaisesRegex(ValueError,"signed subject digest"):
            check_verified_signature(verified,subject,raw)
        subject["production_cache_authorized"]=True
        with self.assertRaisesRegex(ValueError,"trust escalation"):
            check_verified_signature(self.cli(raw),subject,raw)
        subject=self.subject()
        subject["missing_abi_proofs"].pop()
        with self.assertRaisesRegex(ValueError,"ABI gap"):
            check_verified_signature(self.cli(raw),subject,raw)

    def test_cpu_absent_digest_and_vulkan_difference_are_blockers(self):
        d=self.evidence()
        d["observations"][0]["binary_observation"]="SAME_HASH_NOT_ABI_PROOF"
        with self.assertRaisesRegex(ValueError,"CPU binary"):
            make_subject(d,current_sha="d"*40,current_run=42,current_attempt=1)
        d=self.evidence()
        d["observations"][1]["binary_observation"]="SAME_HASH_NOT_ABI_PROOF"
        with self.assertRaisesRegex(ValueError,"Vulkan binary"):
            make_subject(d,current_sha="d"*40,current_run=42,current_attempt=1)

if __name__=="__main__":
    unittest.main()
