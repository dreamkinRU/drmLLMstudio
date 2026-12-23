# Core Product Limitations Inventory — 2026-12-23

**Author:** WORKER 02 — Core & Inference
**Base:** main @ `d5dba83` (release v0.1.15, Latest)
**Scope:** partial 0.x local-only portable (owner-accepted)
**Status:** Inventory for Team Lead review. No gate changes proposed.

---

## 1. Verified baseline (main @ `d5dba83`)

All checks run locally on Rust 1.85.0 (pinned Fast/core toolchain):

| Check | Result | Evidence |
|---|---|---|
| `cargo build --workspace --locked` | PASS | 8 crates, 16.7s |
| `cargo test --workspace --locked` | PASS | 235 passed / 0 failed |
| `cargo clippy --workspace --locked --all-targets -- -D warnings` | PASS | clean |
| `cargo fmt --all -- --check` | PASS | clean |
| `python scripts/check_core_architecture.py` | PASS | 8 crates, no cycles, `forbid(unsafe_code)` |
| TS export parity (`export-ts` vs `enums.generated.ts`) | PASS | byte-identical |

Per-crate test counts: drm-contracts 32, drm-storage 15, drm-policy 12, drm-resources 8, drm-platform 8, drm-runtime 26, drm-llm 93, drm-composition 41.

### Integrated fixes verified in main

| Fix | Commit | Status |
|---|---|---|
| #291 — Qwen3-family thinking recovery in Auto stream | `f771c42` | In main, released in v0.1.15 |
| #292 — native fixture admission gate (pinned reference only) | `d36f87e` | In main, released in v0.1.15 |
| #289 — owner physical acceptance (Windows 10 + RX 7800 XT / Vulkan) | evidence packet | Accepted 2026-12-23, issue closed |
| #244 — Ollama blob model validation mismatch | closed | Fixed via shared `is_resident_model_file_name` in `drm-llm::local_wire` |
| Local GGUF chat fixes (#225/#228) | earlier | In main, accepted by owner |

**Windows/Vulkan physical re-verification: NOT_RUN** — no component in the accepted inference path was changed by this inventory.

---

## 2. What is implemented and working (Core zone)

### 2.1 Local inference path (host-owned, S06-01 variant B)
- **Model selection & validation:** `LocalInference::select_model` → `valid_model` → `validate_model_kind` → GGUF header/architecture inspection (`drm-llm::gguf`). Supports `.gguf` and Ollama `sha256-<64hex>` blob names via shared `is_resident_model_file_name`.
- **Model discovery:** `discover_model_files` (Tauri `models.rs`) — bounded directory scan + Ollama store manifest parsing. Read-only, no symlinks, 20k file / 256 result limits.
- **Resident worker lifecycle:** `ResidentWorker` (Tauri) spawns `drm-stdio-local-worker.exe` with `.env_clear()` + explicit `DRM_LOCAL_*` vars. Warm model reuse across turns; kill+reap on error/cancel/timeout.
- **Native decode:** `tools/llama-native/src/lib.rs` — `decode_conversation` with chunked prefill, cancellation checks between native calls, Qwen3 thinking recovery (#291), measured metrics (prefill_ms, first_token_ms, tokens_per_second, finish_reason).
- **Streaming:** `local_wire` protocol v2 — length-prefixed JSON frames, `TurnGate` watermark fencing, ordered deltas → durable SQLite checkpoints → Tauri events.
- **Cancellation:** host-side `AtomicBool` checked every 25ms in `next_event`; on cancel the resident worker is dropped (not cached), killing the process. No in-worker cancellation signal (by design for unprotected local path).
- **Thinking:** `assistant_context()` extracts final answer from `<think>` blocks for context history; `ResponseMode::{ModelDefault, Fast}` per-turn policy.

### 2.2 Durable storage & history
- **Schema:** SQLite with migrations v1–v3 (schema, history index, ownership). Tables: `sessions`, `generations`, `checkpoints`, `operations`, `schema_migrations`.
- **Durable chat:** `DurableChat` in `drm-composition` — delta visible only after SQLite checkpoint receipt; bounded (16 MiB max generation, 64 KiB max delta, 65,536 max sequence).
- **History reads:** `ReadHistory` (paginated, ownership-checked) and `ReadGeneration` (full record with checkpoint reconstruction + consistency validation) through `Core::submit` with policy gates.
- **Sessions:** `CreateSession` (idempotent via `operations` table), `list_process_sessions` (owner-scoped).

### 2.3 Hardware & status
- **Hardware passport:** CPU brand, logical CPUs, RAM total/available, GPU adapters (DXGI on Windows), OS, architecture — via `drm-platform`.
- **Status:** `StatusResult` DTO through `Core::submit(Command::GetStatus)`.

### 2.4 Contracts
- **DTOs:** `drm-contracts` is Rust source of truth; TS bindings generated via `export-ts` into `packages/contracts/enums.generated.ts` (parity-checked in CI).
- **Adapter contract v0.1:** `readStatus`/`readHardware`/`readHistory`/`readGeneration` implemented end-to-end (PR #231, commit `a8ee14d`).

---

## 3. Remaining product limitations (inventory)

### A. Inference & generation (Block A)

#### A-1: Hardcoded sampler — no user control over generation parameters
**Evidence:** `tools/llama-native/src/lib.rs` — sampler chain is fixed:
```rust
let mut sampler = LlamaSampler::chain_simple([
    LlamaSampler::temp(0.7),
    LlamaSampler::dist(0),
]);
```
No temperature, top-k, top-p, or repeat-penalty configuration exists in `Profile`, `InferenceSettings` (Tauri), or `local_wire::Request::Generate`. Users cannot adjust generation randomness or repetition behavior.

**Impact:** High — standard LLM studio expectation. Low-bit quantized models especially benefit from top-k/top-p/repeat-penalty tuning.

**Blockers:** `local_wire::Request::Generate` is constructed by the Tauri host (`resident_worker.rs`); adding fields breaks host compilation. Env-var path (`DRM_LOCAL_*`) requires host `.env()` additions. Cross-zone change required.

#### A-2: No system prompt support
**Evidence:** `local_wire::Turn` has only `user`/`assistant` fields. `decode_conversation` builds messages from history turns + current prompt; no `system` role is injected into the chat template.

**Impact:** Medium — many models expect a system prompt for proper behavior alignment.

**Blockers:** Requires `local_wire::Turn` or `Request::Generate` extension (host construction site) + native worker template rendering changes.

#### A-3: Generate bypasses Core envelope
**Evidence:** `apps/desktop/src-tauri/src/commands.rs` — `generate_local` calls `LocalInference::start` directly. `Core::submit` rejects `Command::Generate`/`Command::Load` with `CoreError::Unsupported` (`crates/drm-composition/src/submit.rs`).

**Impact:** Medium — documented deferral per ADAPTER_CONTRACT §2. Requires CHAT-06 gate and G2 trust decision.

**Blockers:** Product/Trust decision (Team Lead + owner). Not a code-only change.

#### A-4: Stream subscription bypasses Core
**Evidence:** `apps/desktop/src/localStream.ts` uses raw Tauri `listen()` on events emitted by `local_inference.rs`. No Core-owned stream subscription or replay barrier.

**Impact:** Medium — documented deferral per ADAPTER_CONTRACT §3.4. Requires CHAT-01 (replay/snapshot barrier).

**Blockers:** CHAT-01 implementation in Core, then adapter contract v0.2.

#### A-5: Local mode outside ResourceGovernor
**Evidence:** `docs/core/DECISIONS.md` S06-01 clarification — local mode has `Budget ram_bytes=0`; no VRAM/RAM admission control for local inference.

**Impact:** Low (accepted) — conscious Product First limitation. Review at G4.

### B. Core functionality (Block B)

#### B-1: Inference settings not persisted
**Evidence:** `InferenceSettings` lives in `LocalInference` memory (`Mutex<State>`). No SQLite table or file storage. Settings reset to defaults on app restart.

**Impact:** Medium — users must reconfigure backend/context/threads/gpu_layers after every restart.

**Blockers:** Requires settings persistence design (Core storage or host-local file). `Command::PatchSettings` DTO exists but is not routed through `Core::submit`.

#### B-2: No session rename or delete
**Evidence:** `sessions` table has only `id TEXT PRIMARY KEY` (+ `owner_id` from v3 migration). `StorageWorker` envelope has `ListSessions`, `ReadGeneration`, `ReadHistory`, `Write` — no rename/delete operations. Tauri commands expose `create_session` and `list_sessions` only.

**Impact:** Medium — session list grows indefinitely; no user-facing cleanup.

**Blockers:** Schema migration (v4) + new storage operations + policy actions + Tauri commands. Cross-zone.

#### B-3: Structured errors incomplete (#242)
**Evidence:** These Tauri commands return `Result<T, String>` instead of `Result<T, StructuredError>`:
- `create_session`, `list_sessions` (`commands.rs`)
- `cancel_generation` (`commands.rs`)
- `list_local_models`, `select_local_model`, `configure_local_inference`, `generate_local` (`commands.rs`)

Only `read_status`, `read_hardware`, `read_dialogue_page`, `read_generation`, `read_history` return `StructuredError`.

**Impact:** Medium — frontend cannot programmatically distinguish error categories for these operations.

**Blockers:** Tauri backend changes (off-limits for Core worker). Related to #235 (main.tsx decomposition, Visual zone).

#### B-4: N+1 query pattern in history/context reads
**Evidence:** Two call sites exhibit N+1 behavior:

1. `read_dialogue_page` (`commands.rs`): calls `host.history()` for IDs, then loops `core.submit_process_generation()` per entry (up to 20 individual reads).
2. `conversation_history` (`local_inference.rs`): reads history IDs, then loops `core.submit_process_generation()` per turn (up to `MAX_HISTORY=24` reads).

Each `submit_process_generation` performs **two** storage round-trips (ownership pre-check + execute read) plus policy grant/revoke. For 24 turns: ~48 storage round-trips + ~48 policy operations per generation start.

**Impact:** Medium — measurable latency overhead on every generation start and dialogue page load. Local SQLite queries are fast, but IPC thread-queue + policy overhead accumulates.

**Blockers:** None for Core-side batch API. Host adoption requires Tauri changes (follow-up).

#### B-5: Model registration / load via Core not implemented
**Evidence:** `Command::RegisterModel` and `Command::Load` exist in `drm-contracts` DTO but `Core::submit` returns `CoreError::Unsupported` for both. Model selection goes through `LocalInference::select_model` directly.

**Impact:** Low (deferred) — documented in ADAPTER_CONTRACT §2 as out of scope for v0.1.

### C. Modularity & state ownership (Block C)

#### C-1: S06-01 double ownership — resolved by decision record
**Status:** Not a bug. Variant B confirmed by owner (2026-12-21): local processes are host-owned (`LocalInference`/`ResidentWorker`), Core owns only persistence. Protected path (`WorkerSupervisor`) not yet live. Review at G4.

#### C-2: Protected path infrastructure is dormant
**Evidence:** `bind_generation_worker` is `#[allow(dead_code)]` in `drm-composition`. `tools/llama-native` protected worker binaries require `protected-worker` feature flag. `launcher_exchange.rs` in `drm-llm` has no external callers.

**Status:** Intentional deferral (R1/protected inference outside 0.x scope, issue #159).

#### C-3: Unused public API in drm-llm::gguf
**Evidence:** `inspect_context_length`, `KvGeometry`, `bytes_per_token`, `context_for_budget` are public but have no callers outside `gguf.rs` tests. Built for future resource planning (S08 measured placement).

**Status:** Dormant infrastructure for future measured planner. Not harmful; flagged for awareness.

### D. Performance & resources (Block D)

#### D-1: No measured performance baselines
**Evidence:** Metrics (prefill_ms, first_token_ms, tokens_per_second) are emitted per-generation but not aggregated, baselined, or regression-tracked. No TEL (telemetry) integration.

**Impact:** Low (deferred) — TEL epic is owner-decided (#25). Performance optimization requires measurements first.

#### D-2: Native worker not locally buildable in Linux sandbox
**Evidence:** `tools/llama-native` requires `libclang` for `bindgen` (llama.cpp FFI). Not available in this sandbox. Changes to the native worker can only be verified through CI (Windows runners).

**Impact:** Process limitation — native worker changes have longer iteration cycles.

---

## 4. Proposed implementation sequence

Ordered by (1) user impact, (2) dependency order, (3) zone feasibility.

### Phase 1 — Core-internal improvements (this worker, no cross-zone blockers)

| # | Item | Addresses | Zone | Complexity |
|---|---|---|---|---|
| 1.1 | **Batch generation read API** — `query_generations_batch_owned` in drm-storage + `submit_process_generations_batch` in drm-composition. Single ownership check + single transaction for multiple generation IDs. | B-4 | crates/drm-storage, crates/drm-composition | Low |
| 1.2 | **Sampling config infrastructure** in native worker `Profile` + `local_worker_profile` — add `DRM_LOCAL_TEMPERATURE`/`DRM_LOCAL_TOP_K`/`DRM_LOCAL_TOP_P`/`DRM_LOCAL_REPEAT_PENALTY` env-var reading with defaults matching current behavior. Worker-side only; host adoption is a follow-up. | A-1 (foundation) | tools/llama-native | Medium (CI-only verification) |

### Phase 2 — Cross-zone (requires Team Lead coordination)

| # | Item | Addresses | Zones needed | Prerequisites |
|---|---|---|---|---|
| 2.1 | **Sampling parameters end-to-end** — extend `InferenceSettings` (Tauri) + `local_wire::Request::Generate` + Visual settings UI. | A-1 | Core + Platform + Visual | Phase 1.2, contract agreement |
| 2.2 | **Settings persistence** — durable storage for inference settings. | B-1 | Core + Platform | Design decision (Team Lead) |
| 2.3 | **Structured errors for remaining commands** (#242) | B-3 | Platform + Visual | #235 (main.tsx decomposition) |
| 2.4 | **Session rename/delete** — schema v4 + storage ops + policy + Tauri commands. | B-2 | Core + Platform + Visual | Design decision (Team Lead) |

### Phase 3 — Gated on product/trust decisions

| # | Item | Addresses | Prerequisites |
|---|---|---|---|
| 3.1 | **Generate through Core** (CHAT-06) | A-3 | G2 trust decision, owner sign-off |
| 3.2 | **Stream subscription via adapter** (CHAT-01) | A-4 | Replay/snapshot barrier in Core, adapter contract v0.2 |
| 3.3 | **System prompt support** | A-2 | local_wire protocol extension, host + worker changes |
| 3.4 | **Model registration via Core** | B-5 | Adapter contract v0.2+ |

### Explicitly out of scope (per current release boundaries)
- Protected inference / R1 (issue #159) — deferred by owner
- Local-first Engineering Runtime (issue #25) — owner decision pending
- Resource Governor for local mode (A-5) — review at G4
- Performance baselines (D-1) — TEL epic, owner decision pending

---

## 5. Residual risks

1. **Native worker changes are CI-only verified** — no local build possible (no libclang). Mitigation: keep native worker changes minimal and additive; rely on CI Windows runners.
2. **local_wire protocol is shared with Tauri host** — any protocol field addition breaks host compilation. Mitigation: coordinate all protocol changes through Team Lead.
3. **Accepted Qwen3 thinking behavior** — sampler or template changes risk regressing the owner-accepted behavior (#289). Mitigation: default sampling parameters must exactly match current hardcoded values; flag for re-verification if defaults change.
4. **Batch read API is dormant until host adopts it** — delivers no user value without Tauri follow-up. Mitigation: document as foundation; host adoption tracked as Phase 2 follow-up.

---

## 6. Next step

Implement Phase 1.1 (batch generation read API) as a draft PR. Phase 1.2 (sampling config infrastructure) follows after Team Lead confirms the env-var approach is acceptable for the native worker.
