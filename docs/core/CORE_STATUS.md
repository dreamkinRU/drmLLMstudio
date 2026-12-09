# CORE-01–08 — execution report and residual gates
[prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3). Owner requested all CORE steps and allowed needed PRs without waiting for review. Continued in the existing PR rather than fragmenting the workspace. All eight areas have implementation candidates; **not accepted**. No G0 closure or merge authorization inferred. No untrusted model execution.

| Task | Source / evidence | Candidate scope | Residual |
|---|---|---|---|
| CORE-01 | [report](CORE_01.md) | std-only bootstrap/runtime | Rust build and native acceptance |
| CORE-02 | [report](CORE_02.md) | DTO subset, serde, enum/state/sequence, ts-rs export | complete operation inventory, typed results, canonical fingerprint, actual generated TS |
| CORE-03 | [report](CORE_03.md) | SQLite worker, schema, durable prompt/checkpoint, operation reservation | full domain schema/read/restore, durable effect integration, migration/backup/fault tests |
| CORE-04 | [report](CORE_04.md) | typed composition root, explicit activation | end-to-end scheduler/policy integration, architecture fitness |
| CORE-05 | [report](CORE_05.md) | deny default, grants/challenge/revocation | authenticated IPC, durable dedup, OS vault, brokers, policy/native tests |
| CORE-06 | [report](CORE_06.md) | CPU/RAM/disks/OS, Windows DXGI | NVML, exact GPU/driver/PCIe, native hardware evidence |
| CORE-07 | [report](CORE_07.md) | atomic logical RAM/GPU reservations | measured admission and reconciliation, actual OOM/pressure |
| CORE-08 | [report](CORE_08.md) | owned child supervision, timeouts/cancel directive/kill/reap | verified launch, IPC, Job/AppContainer, descendants and native proof |

## Build evidence
Local environment: Rust/Cargo absent (checked command paths and filesystem), therefore local Rust compile/test/fmt/clippy NOT RUN. Added separate candidate workflow in this PR, read-only permissions, hosted Linux/Windows, no secrets, exact checkout SHA, candidate Rust 1.85.0, lock generation if absent, actual build/test/CLI/export and TypeScript check, clippy/fmt. No workflow result claimed until observed. Cargo.lock removed because old lock was invalid after adding external dependencies; workflow logs real generated lock for review, then commit exact resolved lock separately. Not a required branch check until separately configured; no main protection change. GitHub-hosted Windows is not proof of owner GPU/AppContainer/MXC compatibility. Proposed direct pins: serde 1.0.219, serde_json 1.0.140, ts-rs 10.1.0, rusqlite 0.37.0 bundled, sysinfo 0.33.1, windows 0.58.0; TypeScript 5.8.3 for compatibility test only. These are compatibility candidates, not approved supply chain or vulnerability audit.

## Scope of current candidate
Separate crates only for actual responsibilities: drm-runtime, drm-contracts, drm-storage, drm-policy, drm-resources, drm-platform, drm-composition. Existing Visual/Design files unchanged. No engine workers/inference, no production deployment. Startup/progress/confirmation/queue/resource limits are provisional. Core readiness is blocked until actual build, missing functional work and applicable independent acceptance; no fabricated PASS or gate bypass.


## First actual hosted build
[Ubuntu push job 147966132349](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48204879322/job/147966132349), commit `0c19f71123de0a4ae002e003ddafb225cc2de164`: dependency resolution PASS, workspace check PASS, 51 passed / 0 failed / 1 ignored child-only fixture, runtime smoke PASS, TS exporter and syntax type-check PASS. However ts-rs ignored combined tag/content/deny_unknown_fields attribute, so DTO wire parity was not yet proven. Clippy FAIL (nonminimal_bool) and formatting FAIL. Applied actual rustfmt diff only after verifying every source hunk; fixed the reported Clippy expression; split serde attributes and added typed TS compatibility fixture. Cargo.lock taken verbatim from actual runner generation, not guessed. Rerun required. Independent approval and native owner GPU checks remain OPEN.


## Persistence and policy follow-up
Added exact scoped grants, policy-instance-bound boxed one-use authorization (also addresses observed Clippy large enum), challenge cancellation, bounded generation reads and on-disk reopen tests; local create-session operation effect and replay record share one transaction. Committed actual generated TypeScript from second Ubuntu CI job after its compatibility fixture passed. Added dependency graph/unsafe-boundary architecture fitness check. New changes require rerun; historical CI at `6ed973d` passed build/tests/TS/fmt on Ubuntu, Clippy failed on large Decision variant. Windows at first revision passed build/tests/TS before lint/format failures. Strict serde unknown-field warning is generator limitation, Rust deserialization retains deny_unknown_fields and TS fixture checks supported wire shape. No claim OS trust or independent acceptance.


## Third hosted run
[Ubuntu job 147969061443](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48205736917/job/147969061443) for `1552a71c3a855f38cacbf9a1659467a34d24b0ad`: architecture check, build, 56 passed / 0 failed / 1 ignored fixture, smoke and generated TS compatibility, Clippy PASS; formatting reported 23 hunks. Applied all verified runner rustfmt hunks (no source semantic edits in formatting follow-up). Final revision must be rechecked; no independent approval inferred.


Composition follow-up connects actual Policy + Storage for trusted local session creation with confirmation and durable replay, historical generation reads, read-only status/hardware. Added session DTOs, two tests and explicit rejection of premature inference. Direct local path dependency on drm-contracts reflected in Cargo.lock workspace package entry only (registry hashes unchanged); verify locked build. Generated TS needs regeneration from CI; no manual TS claim.


## Hosted verification and integrated slice
[Run 48205927916](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48205927916) for `89e546161c723786703280b8f87554f47ac61c2f`: Linux and Windows all steps PASS, incl architecture fitness, check, tests, smoke, generated TS parity, Clippy, rustfmt. [Ubuntu job 147971152245](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48206364104/job/147971152245) for integrated follow-up `fe1937c`: build, 58 passed / 0 failed / 1 ignored fixture, smoke, Clippy PASS. TS generation/typecheck completed but tracked binding diff caused export step FAIL; rustfmt reported 11 hunks. Applied all verified runner hunks and exact emitted TS; actual printed Cargo.lock matches committed lock byte-for-byte. Added TS session creation fixture. Final recheck needed. No independent acceptance or actual owner GPU/LLM/isolation proof.


## Local verification of G1 code evidence (2026-12-09, commit 8e978ae)
Sandbox Rust 1.100.0 stable x86_64-unknown-linux-gnu, offline-locked workspace: `cargo build --workspace --locked` PASS; `cargo test --workspace --locked` 80 passed / 0 failed / 1 ignored across 25 suites; `cargo clippy --workspace --locked --all-targets -- -D warnings` PASS (only known ts-rs generator note on `deny_unknown_fields`; serde runtime strictness retained); `cargo fmt --all -- --check` PASS; `scripts/check_core_architecture.py` PASS (8 crates, exact allowed dependency graph, no cycles, `#![forbid(unsafe_code)]` everywhere except drm-platform dxgi); `cargo run -p drm-contracts --bin export-ts` output byte-identical to checked-in `packages/contracts/enums.generated.ts`; `tsc --strict --noEmit` (TypeScript 5.8.3) on `packages/contracts/compatibility.fixture.ts` PASS. Hosted main CI at 8e978ae (2026-12-09 04:32 UTC): Core candidate checks, Windows desktop candidate, Windows native llama candidate, Sandbox compatibility and native fixture, Shared CI environment — all success. G1 code-level evidence PASS; formal gate closure still requires independent acceptance and is not claimed.


## G3 groundwork: durable session history (2026-12-09, local, Rust 1.100.0)
Added `sessions.read_history` end to end: `ReadHistoryParams`/`HistoryEntry` DTOs + `Command::ReadHistory` in drm-contracts (TS export regenerated, fixture extended, tsc strict PASS, export parity byte-identical); `Action::ReadHistory` scope/validation in drm-policy (deny-default, session-scoped, limit 1..=1024); `StorageWorker::query_history` + bounded `read_history` in drm-storage (session must exist, insertion order, persisted_seq/bytes limits re-checked, 2 new tests incl. worker roundtrip and bounds). Workspace: 87 passed / 0 failed, clippy -D warnings PASS, rustfmt PASS, architecture check PASS. No schema migration (reads existing generations table); no inference or UI claims.


## G3 groundwork: stream tracker + history through composition (2026-12-09, local, Rust 1.100.0)
T-STREAM: new `drm_contracts::stream::StreamTracker` — per-generation epoch-bound watermark; append/duplicate/resync classification via `classify_delta`, epoch change forces resync reset, terminal states lock the stream (3 tests). G3 wiring: `Command::ReadHistory` now flows through `Core::submit` (policy allow/deny + `CoreResult::History`) into `StorageWorker::query_history`; composition test covers deny for other callers/scopes and empty-history allow. Workspace: 101 passed / 0 failed, clippy -D warnings PASS, rustfmt PASS, architecture check PASS. Replay authorization and actual UI streaming remain open (CHAT-01/CHAT-06).
