# G2 — protected engine boundary, first implementation candidate
[prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3). No merge, no G2 acceptance. Core baseline from commit 4929698; Linux all CI checks PASS and Windows final job pending at initial read. Native owner hardware not proven.

| Task | Implemented | Not yet demonstrated |
|---|---|---|
| TRUST-01 | SHA-256 + exact length content check on trusted opened file handle, bounded reading | Approved build manifest/provenance, dependency inventory, signed trust, actual launch identity and TOCTOU protection |
| SEC-01 | Reviewed pinned sandboxrs-windows API and integration constraints below | Native AppContainer launch, token/Job/ACL/handle/network/GPU proof |
| LLM-01 | Bounded v1 framed control/text codec, negotiation, malformed/truncated/oversize/UTF8 tests | Two real IPC transports, independent bounded queues and cancel priority, process lifecycle, fuzzing |
| LLM-03 | Fixed 24-byte little-endian GGUF v2/v3 header recognition only, synthetic fixtures | Isolated actual metadata/tensor inspection, registry integration, file identity, split checks |
| REF-BASE / LLM-02/04/05 | Not executed | Verified reference model/license/hash, llama-cpp-2 build, protected load/unload, actual fixed prompt generation/cancel/baseline |

## Wire candidate (internal worker protocol, not UI DTO)
28-byte little-endian header: magic DRMF (4), version (u16), kind (u8: 1 control/2 text), reserved zero (u8), connection-scoped generation (u64), sequence (u64), payload length (u32). Control header IDs zero; control payload is strict discriminated JSON, ≤1 MiB; text UTF-8 ≤64 KiB, nonzero generation and sequence. Invalid frames are fatal, not resynchronized. Zero-length payload invalid. Exact u64 not JS Number; external UI still uses string sequence. Explicit channel passed to codec; the actual transport must isolate control from data backpressure; codec alone cannot prove cancel priority. Hello/ack build ID check is compatibility, not trust. No arbitrary exec command. Load artifact ID is not a filesystem path or authorization. All limits and internal wire layout provisional.

## Isolation integration boundary
Source reviewed: [sandboxrs-windows 81e14e5](https://github.com/TarunKurella/sandboxrs-windows/tree/81e14e5567fab1b88236e0b89c6741e8aa5f8f58). Its SandboxChild owns process tree/Job Object and is not std::process::Child. CORE-08 must use a narrow owned-child adapter without downgrading to plain processes. Force AppContainer rather than Auto if policy selects it; explicit narrow RW workspace, approved RO roots, env_clear, handle/stdio allowlist; verify actual token/job before untrusted parsing. Upstream reported tests are not our evidence. No sandbox execution implemented or claimed. MXC later. No binary or real model was launched in this step.

## Trust
sha2 0.10.9 direct pin is a candidate; actual lock resolution in hosted CI and supply review required. Matching digest establishes only matching bytes read from a handle; does not prove signed source, stable path, trust of DLLs or future bytes. The expected hash must come from approved independent metadata. No launch permit produced. Code/data trust separate.

## Evidence
19 new tests authored: 4 SHA-256, 12 protocol, 3 fixed header. Synthetic data only. Hosted CI must validate build/test/Clippy/fmt and actual lock; native model and isolation NOT RUN. No performance numbers asserted.

## Hosted evidence and toolchain constraint
[Ubuntu job 147974578562](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48207375053/job/147974578562), commit `00e9a0f`: actual workspace build and tests 77 passed / 0 failed / 1 ignored fixture. Applied all verified runner rustfmt hunks; exact resolved Cargo.lock captured from runner and restored locked CI (no automatic workspace update). Final revision needs rerun. [Previous CORE run](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48206618821) completed successfully on both OSes. Sandboxrs 0.1.1 at pinned revision declares Rust 1.90 in Cargo.toml, versus existing Core verified 1.85.0. Proposed next step: test an explicitly scoped sandbox build with 1.90+ before deciding a common toolchain upgrade or separately built isolation host; do not lower dependency MSRV or silently weaken isolation. SEC-01 remains NOT RUN. No actual model execution.


## SEC-01 source and compatibility follow-up
[SEC_01](SEC_01.md) records specific upstream ACL, termination, Job memory, probe and cleanup issues. Added isolated Rust 1.90 compile-only experiment with pinned source and four candidate corrections, not native isolation or production fork. CORE-08 generic owned process boundary prepared; no root-exit-as-tree-exit claim. Prior G2 hosted CI for `f37a2ca` fully green Linux/Windows ([run](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48207580126)). Real model launch still blocked pending trust and SEC-01.


## Local verification note (2026-12-09, commit 8e978ae)
`tools/llama-native` release build NOT RUN locally: bindgen requires libclang, absent in this sandbox (UNAVAILABLE, environment limitation, not a code failure). Hosted Windows CI (llama-native.yml) on main at 8e978ae is green, including real CPU backend compile and tests with no model. `tools/sandbox-compat` is `cfg(windows)`-gated compile-only and its pinned upstream is not present locally; hosted sandbox compatibility CI on main is green. Still NOT RUN and not claimed: verified/signed engine binary, real GGUF reference model native smoke (load/generate/cancel/unload), AppContainer token/Job native proof — these require owner hardware and a verified model artifact.


## G2 residual progress (2026-12-09, local, Rust 1.100.0)
LLM-03 extended: bounded GGUF v2/v3 metadata key/value inspection added to `drm-llm::gguf::inspect_metadata` (all scalar types, flat arrays, limits on key/string/array sizes, nested arrays rejected); 6 synthetic-fixture tests, malformed inputs rejected. T-WIRE extended: deterministic xorshift fuzz (fixed seed, 20k bit-flip mutations + exhaustive truncation) — no panics, every accepted frame re-encodes/round-trips. TRUST-01 partial: `scripts/dependency_manifest.py` generates `docs/core/DEPENDENCY_MANIFEST.md` (78 locked packages with source+checksum) — inventory only, not signature/provenance approval. Workspace: 85 passed / 0 failed, clippy -D warnings PASS, rustfmt PASS, architecture check PASS. Still NOT RUN: real model smoke, signed binary, native AppContainer proof.
