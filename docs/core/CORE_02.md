# CORE-02 — contract foundation candidate
Status: PARTIAL implementation candidate, NOT ACCEPTED. Same [prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3), before accepted G0/CORE-01. No dependent production task may infer prerequisite PASS.

## Implemented source scope
Separate std-only drm-contracts crate, no dependency on runtime or platform. Contract version validation; canonical operation/generation/retry/capability/evidence enums; pure operation transition matrix; exact uint64 sequence parser and checked successor; watermark invariant; duplicate/gap classification; minimal Rust-derived TS enum exporter spike. Internal error codes do not constitute full StructuredError DTO. Sequence classification assumes caller has already matched generation/epoch. No authorization, side effects, transport, persistence, replay implementation, or real cancellation. This is intentionally a first subset, not full CORE-02. 12 Rust semantic tests authored.

## Verification
```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --quiet --locked -p drm-contracts --bin export-ts > packages/contracts/enums.generated.ts
tsc --noEmit --strict packages/contracts/enums.generated.ts
```
Rust/Cargo absent in preparation environment; all Rust commands and generated-TS check NOT RUN. Lockfile prepared manually, not validated. No claim exporter compiled or generated a TS file. CORE-01 also still NOT RUN. 
Next within CORE-02: actual build/fmt and tests, validated generator/serialization library, full typed command/request/status/error DTO, shared fixture agreement; Policy and durable effects stay CORE-05/03. No acceptance, merge, CI or branch protection changes.

## Rollback
Remove the scoped crate/package docs and workspace membership together; no persisted data or system state changes.


## DTO follow-up
Added serde + ts-rs compatibility candidate and initial discriminated command DTO, errors, status, snapshot/delta, capability and metrics. Sequence serializes to canonical decimal string. Five new Rust tests. Provisional versions serde 1.0.219, serde_json 1.0.140, ts-rs 10.1.0, selected for compatibility experiment, not final supply acceptance. No real exporter or build executed locally. Full endpoint inventory, nested validation, canonical request fingerprint, fixture integration and wire agreement remain OPEN.
