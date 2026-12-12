"""Fail-closed signed JSON evidence and ABI-gap policy.

Call only after an independent gh attestation verify with strict identity flags.
Never authorizes production cache, binary restoration, or a test bypass.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

HEX40 = re.compile(r"[0-9a-f]{40}\Z")
HEX64 = re.compile(r"[0-9a-f]{64}\Z")
REPO = "dreamkinRU/drmLLMstudio"
SIGNER = ".github/workflows/engineering-signed-provenance.yml"
PREDICATE = "https://slsa.dev/provenance/v1"
SOURCE_RUN = 48909959535
CANDIDATE_RUN = 48911086854
ABI_GAPS = (
    "producer_native_file_digest_inventory_cross_run",
    "candidate_native_file_digest_inventory_cross_run",
    "effective_compiler_and_linker_command_lines",
    "effective_cmake_cache_and_transitive_flags",
    "compiler_binaries_sdk_and_target_abi_verified",
    "exported_symbols_import_libraries_and_object_format",
    "msvc_runtime_linkage_and_static_shared_compatibility",
    "cpu_instruction_and_vulkan_runtime_requirements",
    "reproducible_link_or_explained_binary_digest_differences",
    "clean_candidate_link_with_only_verified_native_reuse",
    "independent_cpu_differential_and_vulkan_link_validation",
    "protected_external_builder_identity_and_signed_native_subject",
)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def make_subject(evidence, *, current_sha, current_run, current_attempt):
    require(isinstance(evidence, dict) and evidence.get("schema") == 1
            and evidence.get("status") == "INDEPENDENT_API_OBSERVATION_NO_NATIVE_RESTORE",
            "invalid independent evidence")
    require(evidence.get("source_run") == SOURCE_RUN
            and evidence.get("candidate_run") == CANDIDATE_RUN,
            "historical GitHub run binding mismatch")
    obs = evidence.get("observations")
    require(isinstance(obs, list) and len(obs) == 2
            and {o.get("mode") for o in obs} == {"cpu", "vulkan"},
            "missing CPU/Vulkan evidence")
    for mode in ("cpu", "vulkan"):
        x = next(o for o in obs if o["mode"] == mode)
        require(x.get("status") == "API_BOUND_COMPATIBLE_INPUTS_ONLY"
                and x.get("independent_github_api_metadata_checked") is True
                and x.get("source_run_id") == SOURCE_RUN
                and x.get("candidate_run_id") == CANDIDATE_RUN,
                "mode evidence not independently API-verified: " + mode)
        require(x.get("compiled_bytes_transferred") is False
                and x.get("compiled_bytes_restored") is False
                and x.get("compiled_bytes_executed") is False
                and x.get("source_compiler_attestation_signature_verified") is False
                and x.get("full_abi_equivalence_verified") is False
                and x.get("production_cache_authorized") is False
                and x.get("cross_revision_compiled_restore_authorized") is False,
                "experiment policy escalation: " + mode)
        for key in ("source_artifact_sha256", "candidate_artifact_sha256",
                    "compatibility_sha256"):
            require(isinstance(x.get(key), str) and HEX64.fullmatch(x[key]),
                    "invalid artifact or input digest: " + key)
        q=x.get("quarantine") or {}
        require(q.get("evidence_restored_to_quarantine") is True
                and q.get("compiled_bytes_restored") is False
                and q.get("execution_authorized") is False,
                "evidence not quarantined")
    require(next(o for o in obs if o["mode"] == "cpu").get("binary_observation")
            == "NO_CROSS_REVISION_BINARY_DIGEST_IN_EVIDENCE",
            "unexpected CPU binary claim")
    require(next(o for o in obs if o["mode"] == "vulkan").get("binary_observation")
            == "DIFFERENT_LINKED_BYTES",
            "Vulkan binary evidence unexpected")
    require(evidence.get("github_api_not_cryptographic_attestation") is True
            and evidence.get("production_cache_authorized") is False
            and evidence.get("cross_revision_compiled_restore_authorized") is False,
            "untrusted source evidence elevated")
    require(isinstance(current_sha, str) and HEX40.fullmatch(current_sha)
            and type(current_run) is int and current_run > 0
            and type(current_attempt) is int and current_attempt > 0,
            "invalid attestation workflow run identity")
    return {
        "schema": 1, "kind": "SIGNED_EXPERIMENTAL_JSON_EVIDENCE_ONLY",
        "repository": REPO, "signer_workflow": SIGNER,
        "checkout_sha": current_sha, "attestation_run_id": current_run,
        "attestation_run_attempt": current_attempt,
        "source_sha": evidence["source_sha"],
        "candidate_sha": evidence["candidate_sha"],
        "source_run": SOURCE_RUN, "candidate_run": CANDIDATE_RUN,
        "source_observation_sha256": sha256(json.dumps(evidence, sort_keys=True,
                                          separators=(",", ":")).encode()),
        "cpu_binary": "NO_CROSS_REVISION_BINARY_DIGEST_IN_EVIDENCE",
        "vulkan_binary": "DIFFERENT_LINKED_BYTES",
        "missing_abi_proofs": list(ABI_GAPS),
        "historical_compiler_signatures_verified": False,
        "protected_binary_builder_verified": False,
        "signed_native_compiled_bytes": False,
        "full_abi_equivalence_verified": False,
        "production_cache_authorized": False,
        "cross_revision_compiled_restore_authorized": False,
        "tests_must_run": True,
    }


def check_verified_signature(verification, payload, subject):
    """Policy over verified gh CLI JSON; NOT a Sigstore cryptographic implementation.

    Caller must enforce repo, signer workflow, source digest, OIDC issuer and
    deny-self-hosted-runners via gh CLI, aborting on nonzero exit.
    """
    require(isinstance(verification, list) and len(verification) >= 1,
            "no cryptographically verified attestations")
    require(isinstance(payload, dict) and payload.get("schema") == 1
            and payload.get("kind") == "SIGNED_EXPERIMENTAL_JSON_EVIDENCE_ONLY",
            "unexpected signed subject")
    require(payload.get("repository") == REPO
            and payload.get("signer_workflow") == SIGNER
            and payload.get("production_cache_authorized") is False
            and payload.get("cross_revision_compiled_restore_authorized") is False
            and payload.get("signed_native_compiled_bytes") is False
            and payload.get("full_abi_equivalence_verified") is False
            and payload.get("protected_binary_builder_verified") is False,
            "signed subject attempted trust escalation")
    require(isinstance(payload.get("missing_abi_proofs"), list)
            and set(payload["missing_abi_proofs"]) == set(ABI_GAPS),
            "ABI gap inventory incomplete")
    digest=sha256(subject)
    verified=0
    for v in verification:
        result=v.get("verificationResult") if isinstance(v, dict) else None
        statement=result.get("statement") if isinstance(result, dict) else None
        if not isinstance(statement, dict) or statement.get("predicateType") != PREDICATE:
            continue
        subjects=statement.get("subject")
        if not isinstance(subjects, list):
            continue
        if not any(isinstance(s, dict) and isinstance(s.get("digest"), dict)
                   and s["digest"].get("sha256") == digest for s in subjects):
            continue
        sig=result.get("signature") or {}
        if not isinstance(sig, dict) or not sig.get("certificate"):
            continue
        stamps=result.get("verifiedTimestamps")
        if not isinstance(stamps, list) or not stamps:
            continue
        verified+=1
    require(verified > 0, "no verified signed subject digest or timestamp")
    return {"schema": 1, "status": "SIGNATURE_VERIFIED_FOR_JSON_EVIDENCE_ONLY",
            "sha256": digest, "verified_attestations": verified,
            "signer_workflow_cli_enforced": True,
            "signed_native_compiled_bytes": False,
            "trusted_builder_verified": False,
            "full_abi_equivalence_verified": False,
            "production_cache_authorized": False,
            "cross_revision_compiled_restore_authorized": False}


def main(argv=None):
    p=argparse.ArgumentParser(description=__doc__)
    sub=p.add_subparsers(dest="command", required=True)
    create=sub.add_parser("prepare")
    create.add_argument("--evidence",type=Path,required=True)
    create.add_argument("--output",type=Path,required=True)
    create.add_argument("--checkout-sha",required=True)
    create.add_argument("--run-id",type=int,required=True)
    create.add_argument("--attempt",type=int,required=True)
    check=sub.add_parser("verify-policy")
    check.add_argument("--subject",type=Path,required=True)
    check.add_argument("--verification",type=Path,required=True)
    check.add_argument("--output",type=Path,required=True)
    a=p.parse_args(argv)
    if a.command == "prepare":
        o=make_subject(json.loads(a.evidence.read_text(encoding="utf-8")),
                       current_sha=a.checkout_sha,current_run=a.run_id,
                       current_attempt=a.attempt)
    else:
        raw=a.subject.read_bytes()
        o=check_verified_signature(
            json.loads(a.verification.read_text(encoding="utf-8")),
            json.loads(raw),raw)
    a.output.parent.mkdir(parents=True,exist_ok=True)
    a.output.write_text(json.dumps(o,indent=2,sort_keys=True)+"\n",encoding="utf-8")
    print(json.dumps({"status":o.get("status",o.get("kind")),
                      "production_cache_authorized":False,
                      "cross_revision_compiled_restore_authorized":False}))
    return 0


if __name__=="__main__":
    try:
        sys.exit(main())
    except (OSError,ValueError,TypeError,KeyError,json.JSONDecodeError) as e:
        print("FAIL CLOSED: "+str(e),file=sys.stderr)
        sys.exit(1)
