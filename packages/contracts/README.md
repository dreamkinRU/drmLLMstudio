# Shared contracts — candidate
Rust source of truth: [drm-contracts](../../crates/drm-contracts/src/lib.rs) and [DTO](../../crates/drm-contracts/src/dto.rs).
Proposed serde + ts-rs compatibility spike; the exporter emits enums and initial DTO declarations. Generate only after an actual Rust build:
```sh
cargo run --quiet --locked -p drm-contracts --bin export-ts > packages/contracts/enums.generated.ts
tsc --noEmit --strict packages/contracts/enums.generated.ts
```
No checked-in generated output until real export. Initial command subset only, not a complete endpoint registry or security boundary. Full command coverage, nested validation, canonical fingerprint and wire framing still require task-level review.