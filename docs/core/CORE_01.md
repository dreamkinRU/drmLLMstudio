# CORE-01 — bootstrap candidate
Status: implementation candidate, NOT ACCEPTED. Prepared in [prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3) after Owner directed continuation of CORE-01. G0 remains OPEN; no merge or release authorization. No dependent production task may claim this gate passed.
 
## Scope
One Cargo workspace and one non-publishable crate `drm-runtime` (0.0.0 internal package identifier, not product version). Synchronous, std-only lifecycle Created → Ready → Stopped, explicit state/status/error, duplicate shutdown safe, invalid transitions rejected, independent instances. CLI smoke boot/status/shutdown; no model, engine, UI, storage, network listener, background tasks or unsafe code. No placeholder crates. No promise of actual inference, full lifecycle management, policy, cancellation or GPU compatibility. Shared DTOs remain CORE-02 scope.

## Reproduction
Proposed minimum compiler 1.85, edition 2021, no external dependencies. Exact supported toolchain pin remains for build verification; lockfile is prepared by hand for the dependency-free workspace and has not been validated by Cargo. On a trusted machine with Rust and Cargo installed:
```sh
rustc -Vv
cargo -V
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p drm-runtime --bin drm-core-smoke -- self-check
```
Expected smoke output (not observed):
```text
core.state=ready model_required=false
core.state=stopped
```
8 unit tests and 4 CLI integration tests authored. All Rust compile, lint, test, smoke, Windows compatibility and resource measurements NOT RUN: current preparation environment has no Rust/Cargo and official Rust distribution hostname failed DNS resolution. No invented PASS. Record actual toolchain, target, commands, outputs and exit status; review formatting/lockfile against real toolchain. Independent G0 acceptance and branch protection remain open. No automatic CI or administrative changes.

## Rollback
Revert scoped candidate files in this PR; no persisted data or system state changes. Continue CORE-02 only after compatible workspace and accepted contract prerequisites.
