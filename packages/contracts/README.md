# Shared contracts — candidate
Rust source of truth: [drm-contracts](../../crates/drm-contracts/src/lib.rs).
The first dependency-free exporter emits only enum unions and contract version:
```sh
cargo run --quiet --locked -p drm-contracts --bin export-ts > packages/contracts/enums.generated.ts
tsc --noEmit --strict packages/contracts/enums.generated.ts
```
Do not treat this as the complete shared DTO, JSON serialization, authorization, IPC or generated TypeScript package. No generated file committed until the Rust exporter can actually run. Full DTO design, ts-rs/Specta selection, compatibility and golden fixtures remain open. No Visual code changed.
