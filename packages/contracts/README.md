# Shared contracts — candidate
Rust source of truth: [drm-contracts](../../crates/drm-contracts/src/lib.rs) and [DTO](../../crates/drm-contracts/src/dto.rs).
The checked-in [generated TypeScript](enums.generated.ts) is actual output from the Rust exporter on hosted CI, not a handwritten schema. Verify with:
```sh
cargo run --quiet --locked -p drm-contracts --bin export-ts > packages/contracts/enums.generated.ts
tsc --noEmit --strict packages/contracts/compatibility.fixture.ts
git diff --exit-code -- packages/contracts/enums.generated.ts
```
Candidate envelope: contractVersion, operationId, request (discriminated command/params). This explicitly nested shape is a proposed semantic wire refinement, not final approved IPC framing. Rust retains strict unknown-field rejection; TypeScript is structurally typed and cannot replace runtime validation. ts-rs 10.1 warns about the enum deny_unknown_fields attribute, but actual command discriminants/params and exact string sequence checked by fixture. Full future endpoint inventory, nested domain validation and wire agreement remain open. No UI mutation authority is inferred.
