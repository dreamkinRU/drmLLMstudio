# Stage 7 — signed JSON provenance and ABI gaps (experimental only)

Status: **NOT PRODUCTION APPROVED**. This document states design and testable
criteria, not an accepted signed-build result. See the GitHub run and signed
artifact only after the new workflow finishes and independent verification.

## Observed source facts

Previous accepted HEAD: cb5b6b210258f32718ebc0b09cab40a7c9bc0ee0,
tree 85a0e05940a5dd1eadcc38f6a73d03a7c826e5f0,
14/14 workflows SUCCESS, 9/9 required gates PASS, cycle.seconds=524.

GitHub Actions runs 48909959535 (6c8abaaa4ada32ee8867f0518a1ad75cef08aa08)
and 48911086854 (a680bf3cc03ea4b29aef5a92c1edf3113bc1b9fa) produced
CPU and Vulkan evidence. GitHub run/job/artifact APIs and full ZIP SHA256
were independently verified by the Stage 6 workflow
48915290367 (SUCCESS), artifact 16589594293. Source and candidate
compatibility_sha256 values match for both backends. Vulkan executable
SHA256 differs across commits; CPU has no cross-revision binary SHA256
inventory. These are **not** ABI equivalence proofs.

## Cryptographic signature experiment

The separate workflow
.github/workflows/engineering-signed-provenance.yml:

1. Runs only for source changes to the new signed policy/tests/workflow (or
   explicit dispatch); no background native compilation, no compiled-cache
   restoration, no access to production caches.
2. Checks out the exact PR head SHA and verifies repository identity.
3. Independently re-reads both historical run/job/artifact inventories and
   checks the four ZIP SHA256 and JSON quarantine evidence.
4. Produces a JSON subject that preserves the historical source/candidate
   SHA and artifacts, and explicitly lists unresolved ABI gaps. It must
   assert production_cache_authorized=false, signed_native_compiled_bytes=false,
   cross_revision_compiled_restore_authorized=false.
5. Generates an OIDC/Sigstore attestation for **that JSON subject only**
   using actions/attest pinned at Git commit
   1e69f48acb82d1966a394da916b4c1698aa569d6 (GitHub tag v4.2.2).
   Signing uses minimal required id-token:write and attestations:write;
   checkout never persists credentials.
6. Uses gh attestation verify with the offline signed bundle, expected
   repository, exact signer workflow, source digest, GitHub OIDC issuer,
   and denial of self-hosted runners. The independent Python policy also
   checks the subject SHA256, SLSA predicate, certificate metadata and
   verified signed timestamps. Missing claims or invalid signatures fail.
7. Uploads only JSON and the Sigstore bundle, never native artifacts.

The certificate authenticates the **workflow execution identity**,
not the compiler toolchain, ABI, or an independently controlled,
protected builder. Because the workflow itself is in the PR and can be
edited in the PR branch, a successful signature is **not** sufficient
for production cache authorization. There is deliberately no restore
code, no CARGO_TARGET_DIR injection and no test bypass.

## ABI gaps blocking cross-SHA reuse

Every missing item in ABI_GAPS (signed_provenance_policy.py) is required
before any proposal to trust native compiled artifact reuse. Key gaps:

* No independently checked producer/candidate per-native-binary SHA256
  inventory and no signed compiled-native-binary subject.
* Effective CMakeCache, compile and link commands, all transitive compiler
  flags and CPU/Vulkan feature settings have not been compared across runs.
* MSVC object format, exported/imported symbols, CRT/static/shared linkage
  and target/runtime ABI compatibility are not proven by a fingerprint.
* CPU instruction requirements and Vulkan SDK/runtime/driver requirements
  are not independently validated.
* Vulkan linked executable bytes differ across source revisions, cause
  unproven. CPU has no cross-revision executable digest.
* No clean candidate link/test using **only** separately attested native
  inputs has been performed. No independently protected producer workflow
  has signed native compiled outputs.

A cryptographically valid signature over a JSON record cannot upgrade
its self-reported claims or fill these gaps. The expected Stage 7 verdict
is **SIGNED_EXPERIMENTAL_JSON_EVIDENCE_ONLY**; the signed-policy output
must still say full_abi_equivalence_verified=false,
trusted_builder_verified=false and
cross_revision_compiled_restore_authorized=false.

## Future acceptance criteria (not fulfilled)

Approval, if ever requested in a separate authorization, would require
protected builder workflow identity, external signed native artifact and
input manifests, reproducible or explained binary digests,
independently proven ABI, clean cold baseline, isolated genuine
cross-revision restore differential tests, and unchanged required
security and functional gates (TRUST-01, SEC-01, CHAT-06).
Until then: GGML_CCACHE=OFF and production compiled cache NOT APPROVED.

References:
- https://github.com/actions/attest/blob/main/README.md
- https://cli.github.com/manual/gh_attestation_verify
- https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations
