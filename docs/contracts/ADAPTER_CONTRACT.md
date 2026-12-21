# Adapter Contract — Visual ↔ Core — v0.1 PROPOSED

[Shared semantic contract](CONTRACTS.md) · [Fixture plan](FIXTURE_PLAN.md) · [Integration](../INTEGRATION.md) · [Recovery plan](../product/recovery/README.md)

Status: **PROPOSED** (interface stable for implementation). This document defines the versioned adapter interface for recovery step 3 («Отвязать интеграцию»). It does not replace CONTRACTS.md v0.2; it narrows the scope to the Visual↔Core boundary. Rust `drm-contracts` remains source of truth for DTOs.

Implementation status (2026-12-21, PR #231):
- **Core side: IMPLEMENTED** (commit `a8ee14d`) — DTOs in `drm-contracts`, Tauri commands return contract DTOs, `enums.generated.ts` regenerated. Verified on pinned Rust 1.85.0: build/test/clippy/fmt/TS-parity/architecture PASS. Desktop Tauri build covered by CI only (sandbox lacks glib).
- **Visual side: IN PROGRESS** — split into issues #232 (adapter.ts), #233 (adapter-fixture.ts), #234 (tauri-adapter.ts). main.tsx decomposition and diagnostics.ts migration are follow-up issues (#235).
- **Boundary guard: ADDED** — `scripts/check-no-tauri-imports.mjs` (allowlist mode now, `--strict` after migration).

**Unblocking note for workers:** implementation on #232–#234 may start IMMEDIATELY in draft PRs branched from `vibe/adapter-contract-b13ef1` (contains the generated DTO types). Sign-off (§8) gates only merge to `main`, NOT the start of implementation — this was already allowed by §8 and is restated here after worker feedback. Order: #232 first, then #233 and #234 in parallel, then joint acceptance (§6).

---

## 1. Problem statement

Current state (main @ `e58fe56`):

| # | Problem | Evidence | Contract reference |
|---|---|---|---|
| S05-04 | Frontend local types duplicate Rust DTOs | `apps/desktop/src/main.tsx` defines `Status`, `Hardware`, `SavedDialogue`, `DialoguePage`, `HistoryItem`, `LocalModel`, `ModelCandidate`, `ActiveGeneration`, `InferenceSettings` — none imported from `packages/contracts/enums.generated.ts` | §3.1 |
| S05-06 | `main.tsx` combines settings, chat state, Tauri calls, subscriptions | 76 KB single file, 20+ direct `invoke()` calls | §4 |
| S06-01 | Double process ownership: `LocalInference` (Tauri) vs `WorkerSupervisor` (Core) | `apps/desktop/src-tauri/src/local_inference.rs` manages resident model process; `crates/drm-composition` has `WorkerSupervisor` | §5 |
| S09-09 | CI not split: one workflow for `apps/desktop` + `packages/visual` | `.github/workflows/desktop-candidate.yml` | out of scope for v0.1 |
| — | Tauri commands bypass Core envelope | `generate_local`, `configure_local_inference`, `select_local_model` call `local_inference.rs` directly, not `Core::submit` | §5 |
| — | Stream via raw Tauri events | `apps/desktop/src/localStream.ts` uses `listen()` from `@tauri-apps/api/event` | §3.4 |

---

## 2. Scope of v0.1

**In scope** — the first vertical slice (recovery step 3, first candidate `read_status`):

1. Adapter interface definition (TypeScript, platform-agnostic)
2. Tauri implementation of the adapter (single file authorized to import `@tauri-apps/api`)
3. Core-side: route `read_status` and `read_history` through `Core::submit` with `OperationRequest` envelope
4. Type alignment: frontend imports types from `packages/contracts/enums.generated.ts`, local duplicates removed for in-scope operations

**Out of scope for v0.1** (follow-up versions):

- `generate_local` / `inference.generate` routing through Core (requires CHAT-06 gate, G2 trust)
- `LocalInference` vs `WorkerSupervisor` resolution (S06-01, requires Core-worker decision record)
- Stream subscription via adapter (requires CHAT-01 replay/snapshot barrier)
- CI split (S09-09)
- Settings patch/apply/revert (requires CORE-02 completion)
- Model discovery/registration (`list_local_models`, `select_local_model`)
- Portable updater commands

---

## 3. Adapter interface specification

### 3.1 Design principles

1. **Rust is source of truth.** All DTO types referenced by the adapter MUST be exported from `crates/drm-contracts` via `cargo run -p drm-contracts --bin export-ts` into `packages/contracts/enums.generated.ts`. Frontend MUST NOT redefine these types locally.
2. **Single Tauri import boundary.** Only files under `apps/desktop/src/adapters/` MAY import `@tauri-apps/api`. All other frontend code imports the adapter interface from `packages/visual/adapter.ts`.
3. **Platform-agnostic interface.** `packages/visual/adapter.ts` MUST NOT import Tauri, DOM, or Node APIs. It MUST be usable in a plain browser context with a fixture implementation.
4. **Errors are structured.** Adapter methods reject with `StructuredError` (from generated types), never raw strings. Transport-level failures (IPC disconnect) are wrapped into `StructuredError` with `category: "transport"`.
5. **Caller identity is not a UI claim.** The adapter does not pass caller identity; Core derives it from the authenticated IPC boundary. The adapter only passes operation params.

### 3.2 File layout

```
packages/visual/
  adapter.ts          ← interface definition (this contract, §3.3)
  adapter-fixture.ts  ← browser-safe fixture implementation (marked, no real Core)

apps/desktop/src/
  adapters/
    tauri-adapter.ts  ← ONLY file importing @tauri-apps/api/core + /event
    index.ts          ← re-exports the constructed adapter instance

packages/contracts/
  enums.generated.ts  ← generated from Rust, DO NOT EDIT (existing)
```

### 3.3 Interface definition (normative for v0.1)

```typescript
// packages/visual/adapter.ts — platform-agnostic, NO Tauri/DOM/Node imports.
// Normative for v0.1.
//
// DTO types are ALREADY generated (PR #231, commit a8ee14d) in
// packages/contracts/enums.generated.ts: StatusResult, GpuInfo, HardwarePassport,
// HistoryRecord, HistoryPage, HistoryEntry, StructuredError, GenerationState.
// IMPORT them — never redeclare DTO interfaces locally.
//
// Import path from packages/visual/: "../contracts/enums.generated"
// (one level up, no ".ts" extension: project uses moduleResolution "Bundler",
// see apps/desktop/tsconfig.json; same style as main.tsx imports).

import type {
  StructuredError,
  StatusResult,
  HardwarePassport,
  HistoryRecord,
  HistoryPage,
} from "../contracts/enums.generated";

export type {
  StructuredError,
  StatusResult,
  HardwarePassport,
  HistoryRecord,
  HistoryPage,
} from "../contracts/enums.generated";

export const ADAPTER_CONTRACT_VERSION = "0.1" as const;

// ---- The adapter interface ----
export interface CoreAdapter {
  readonly contractVersion: typeof ADAPTER_CONTRACT_VERSION;

  /** Read-only. Maps to Tauri "read_status" (Command::GetStatus). */
  readStatus(): Promise<StatusResult>;

  /** Read-only. Maps to Tauri "read_hardware" (Command::HardwareSnapshot). */
  readHardware(): Promise<HardwarePassport>;

  /**
   * Read-only. Maps to Tauri "read_dialogue_page" → HistoryPage.
   * Normative semantics (pinned 2026-12-21 after #239/#240 review):
   * - limit: integer 1..=20 = MAX entries returned. Adapters truncate
   *   client-side; host page size 20 is an internal detail. When truncating,
   *   nextCursor = generationId of the LAST RETURNED entry (host resumes
   *   after that id). When not truncating, nextCursor comes from the host.
   * - after: generationId cursor; unknown cursor → storage.not_found.
   * - unknown sessionId → storage.not_found (§3.5); never an empty page.
   * - ALL implementations (Tauri, fixture) must behave identically for the
   *   same (sessionId, limit, after) — required for joint acceptance (§6).
   */
  readHistory(sessionId: string, limit: number, after?: string): Promise<HistoryPage>;

  /** Read-only. Maps to Tauri "read_generation" (Command::ReadGeneration). */
  readGeneration(generationId: string): Promise<HistoryRecord>;
}

/** Every adapter method rejects with this shape, never a raw string. */
export type AdapterError = StructuredError;

/** Type guard for adapter errors. */
export function isAdapterError(e: unknown): e is AdapterError {
  return (
    typeof e === "object" && e !== null &&
    "code" in e && "category" in e && "operationId" in e &&
    "message" in e && "retry" in e && "stateImpact" in e
  );
}
```

### 3.4 Stream subscription — deferred

Stream subscription (`inference.subscribe`, delta/snapshot handling) is **explicitly deferred** from v0.1. Reasons:

- CHAT-01 (replay/snapshot barrier) is not yet implemented in Core
- Current `localStream.ts` uses raw Tauri `listen()` on events emitted by `local_inference.rs`, which bypasses Core entirely
- Adding stream to the adapter before Core owns the stream would codify the bypass

v0.2 of this contract will add:

```typescript
// PREVIEW — NOT in v0.1, do not implement yet.
subscribe(generationId: string, lastSeenSeq: string, epoch: string): Promise<Subscription>;
unsubscribe(subscriptionId: string): Promise<void>;
```

### 3.5 Error model

All adapter methods reject with `StructuredError` (generated type). Minimum error codes:

| Code | Category | When |
|---|---|---|
| `contract.unsupported_version` | `contract` | Core rejects `contractVersion` mismatch |
| `policy.denied` | `policy` | Caller not authorized for the operation/scope |
| `storage.not_found` | `storage` | Session/generation ID does not exist |
| `storage.unavailable` | `storage` | SQLite unavailable or disk full |
| `transport.ipc_failed` | `transport` | Tauri invoke itself failed (wrapped by adapter) |
| `core.unavailable` | `core` | Composition root not initialized |

---

## 4. Decomposition of `main.tsx` (Visual-worker scope)

Target state after Visual-worker PR:

```
apps/desktop/src/
  main.tsx              ← thin composition root: construct adapter, mount React tree
  adapters/
    tauri-adapter.ts    ← CoreAdapter impl via invoke(); ONLY Tauri import site
    index.ts
  hooks/
    useChat.ts          ← chat state machine (was: inline in main.tsx)
    useSessions.ts      ← session list state (was: inline in main.tsx)
  platform/
    diagnostics.ts      ← DELETE after migration; replaced by adapter
    preferences.ts      ← keep (localStorage, not Core)
    updates.ts          ← keep for now (updater out of v0.1 scope)
  localStream.ts        ← keep for now (stream out of v0.1 scope), mark deprecated
```

Rules:

- `main.tsx` MUST NOT contain `invoke(` after migration
- `main.tsx` SHOULD be < 200 lines (composition + providers only)
- Components receive data via hooks, hooks call `adapter.*`, nothing else calls `invoke`
- `packages/visual/` files MUST NOT import from `apps/desktop/` (dependency direction: app → package, never package → app)

---

## 5. Core-side routing (IMPLEMENTED in PR #231, commit `a8ee14d`)

### 5.1 New DTOs in `crates/drm-contracts/src/dto.rs` (added in `a8ee14d`)

```rust
// Add to dto.rs; export via typescript_dtos! macro.

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct StatusResult {
    pub state: String,
    pub model_required: bool,
    pub inference_available: bool,
    pub app_version: Option<String>,
    pub release_tag: Option<String>,
    pub update_result: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct GpuInfo {
    pub name: String,
    pub dedicated_bytes: Option<String>,
    pub software: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct HardwarePassport {
    pub cpu: Option<String>,
    pub logical_cpus: Option<u32>,
    pub ram_total_bytes: Option<String>,
    pub ram_available_bytes: Option<String>,
    pub gpus: Option<Vec<GpuInfo>>,
    pub os: Option<String>,
    pub architecture: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct HistoryRecord {
    pub generation_id: String,
    pub session_id: String,
    pub prompt: String,
    pub text: String,
    pub state: GenerationState,
    #[ts(type = "string")]
    pub persisted_seq: Sequence,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct HistoryPage {
    pub entries: Vec<HistoryRecord>,
    pub next_cursor: Option<String>,
}
```

Register all four in `typescript_dtos!()` and regenerate `packages/contracts/enums.generated.ts` via CI (never hand-edit the generated file).

### 5.2 Tauri command changes in `apps/desktop/src-tauri/src/main.rs` (applied in `a8ee14d`)

| Current command | Change |
|---|---|
| `read_status` | Route through `Core::submit` with `Command::GetStatus`; wrap result in `OperationRequest` envelope; return `StatusResult` DTO (not local `Status` struct) |
| `read_hardware` | Route through `Core::submit` with `Command::HardwareSnapshot`; return `HardwarePassport` DTO |
| `read_history` | Return `HistoryPage` DTO (with `nextCursor`); route through `Core::submit` with `Command::ReadHistory` |
| `read_generation` | Return `HistoryRecord` DTO; keep existing session-ownership check |
| `read_dialogue_page` | **Deprecate** in favor of `read_history` with pagination; remove after Visual-worker migrates |
| `generate_local`, `configure_local_inference`, `select_local_model` | **No change in v0.1** — explicitly out of scope (see §2) |

### 5.3 S06-01 (double ownership) — decision required, not solved by v0.1

`LocalInference` (`local_inference.rs`) and `WorkerSupervisor` (`drm-composition`) both manage model processes. Resolving this requires a decision record in `docs/core/DECISIONS.md` before any code change. **v0.1 does not touch this.** The Core-worker MUST NOT refactor `local_inference.rs` in the v0.1 PR.

---

## 6. Verification gates

### Core-worker PR MUST pass:

```sh
cargo build --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt --all -- --check
python scripts/check_core_architecture.py
cargo run --quiet --locked -p drm-contracts --bin export-ts > /tmp/enums.ts
diff /tmp/enums.ts packages/contracts/enums.generated.ts  # must be identical after commit
```

### Visual-worker PR MUST pass:

```sh
cd apps/desktop && npm run build
cd apps/desktop && npx tsc --strict --noEmit
# Import-boundary check (script to be added by Visual-worker):
node scripts/check-no-tauri-imports.mjs  # fails if any file outside apps/desktop/src/adapters/ imports @tauri-apps/api
```

### Joint acceptance (both PRs merged):

One scenario passes in **both** environments with the same adapter interface:

1. **Browser + fixture**: `packages/visual/adapter-fixture.ts` returns marked synthetic data; UI renders status/hardware/history from fixture
2. **Tauri + real Core**: same UI code path, real data through `tauri-adapter.ts`
3. Screenshot comparison of both runs — layout identical, data source labeled

---

## 7. Version history

| Version | Date | Change |
|---|---|---|
| 0.1 | 2026-12-21 | Initial adapter contract: status, hardware, history, generation read. Stream, generate, settings, models deferred. |

---

## 8. Sign-off

This contract is PROPOSED. It requires review sign-off from:

- [ ] Contracts owner (this document)
- [ ] Core reviewer (§5 feasibility)
- [ ] Visual reviewer (§3.3, §4 feasibility)
- [ ] Platform reviewer (Tauri command changes in §5.2)

Until sign-off, both workers MAY implement against this document in draft PRs. No merge to `main` before sign-off.
