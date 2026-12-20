# Portable 0.1.7 — candidate inventory

PR #193. Version authority: `apps/desktop/src-tauri/tauri.conf.json`. Do not bump until acceptance. Distribution is Portable only; individual in-app file updates, no NSIS or recurring distribution ZIP.

- GGUF metadata: `crates/drm-llm/src/gguf.rs`.
- Chat projection and continuation: `apps/desktop/src/chatPresentation.ts`.
- UI and renderer: `apps/desktop/src/main.tsx`.
- Build cache evidence: `docs/BUILD_CACHE_KNOWLEDGE.md`.

Baseline aa45fea7: Fast 50615757851 and Production 50615757845 passed. New changes require fresh CI. Hybrid recurrent memory remains unknown; do not auto-apply a conventional KV estimate to hybrid models. Physical Vulkan acceptance is separate from CI.

## MASTER handoff — 2026-12-20

Source checkpoint: 727b581ec2cff78ec21d46fa99b7fa23eb38e647. Branch fix/product-quality-vulkan-20261214; main/base 54a8246e9f14c7b99a2fcf0c8b59dcca8b240ec1. PR193 open, Draft, not merged. This documentation commit does not change application sources.

### Implemented milestones
- Local GGUF CPU/Vulkan resident worker, Qwen chat template, streaming, Stop, SQLite history, model selection, in-app Portable update. Physical device acceptance must be distinguished from CI.
- Compact workspace, persistent console/status footer, device and VRAM telemetry, collapsible Runtime details (082945f4); measured VRAM only when valid Vulkan metrics exist.
- Offline Markdown/TeX subset (568dd47f): fractions, roots, scripts, common symbols; no external renderer dependency. Complex environments not supported.
- Checked conventional attention KV geometry (3534aebb); scalar GGUF metadata exposed through Tauri to UI (fc8b4cbf); conservative context/GPU placement estimate (5bdb2be4), TS syntax fix (ce5f5d91).
- Continuation prompt preserves original question, exact suffix/prefix overlap removal in display, raw SQLite unchanged (ad0ef087). Separate continuation generation in same session; semantic dedup not implemented.
- Browser assertions aligned with footer and collapsed Runtime panel (7d30749b, aa45fea7); Portable documentation updated.
- 727b581e: bounded metadata array traversal, live continuation projection, block formula delimiter correction, candidate inventory. MASTER reports are PARTIAL, not full acceptance.

### Queue and ownership
Protocol #165 and registry #170: READY without valid CLAIM for 300 seconds -> MASTER_TAKEOVER -> MASTER implements directly. Do not wait for idle workers or duplicate assignments. Late workers must not edit taken-over tasks. #194–202 already integrated and closed; #190–192 historical PR164, do not replay stale patches.
- #203 takeover comment 7885424377; report 7885431358: bounded GGUF traversal implemented; hybrid memory outstanding.
- #204 takeover 7885424750; report 7885431765: continuation projection integrated; history tests outstanding.
- #205 takeover 7885425197; report 7885432135: formula delimiter fix; renderer tests outstanding.
- #206 takeover 7885425563; report 7885432486: candidate inventory; final organization/acceptance outstanding.
All four reports refer to 727b581e. Do not close solely on a partial report.

### CI evidence
- aa45fea7: Fast 50615757851 PASS, Production 50615757845 PASS (previous baseline).
- 727b581e: Fast [50616413038](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50616413038) SUCCESS, Production [50616413024](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50616413024) in_progress at handoff read. Recheck current results; do not assume PASS.
- Warm cache baseline 53d0b212: Fast 50611907677 and Production 50611907674 PASS, zero Cargo Compiling/Downloaded in relevant jobs. See BUILD_CACHE_KNOWLEDGE.md and 36066025. Preserve exact and compatible caches, content-verified timestamp restoration, pinned dependencies and offline-first behavior. Zero recompilation applies to unchanged inputs only.

### Next agent — priority order
1. #203: finish hybrid memory. Read actual pinned llama.cpp architecture metadata (llama-cpp-sys-2 0.1.161); distinguish full-attention layers from recurrent layers, KV bytes per token from fixed recurrent state, total weight bytes from active MoE parameters. Do not guess keys, dimensions or recurrent state layout. Existing estimate uses file size as weight proxy and dedicated capacity, not free VRAM; unknown hybrid geometry must disable automatic apply. Account for graph/buffer overhead and selected device; distinguish measured from estimated. Add bounded parser and hybrid geometry tests. Inspect array skip bounds and behavior on tokenizer arrays.
2. #204: verify live/saved/copy continuation paths, repeated continuations, cancellation, token limit and SQLite reload; test exact overlap without changing raw history.
3. #205: test streaming Markdown tables, lists, incomplete formulas, currency and code fences; improve actual rendering rather than adding dependencies unnecessarily.
4. #206: reconcile version/docs and reports, close only accepted work. Version authority tauri.conf.json; npm 0.0.0 is internal placeholder.
5. Finish Fast/Production and real Portable acceptance. No NSIS, no extra distribution ZIP; technical updater ZIP and checksum retained. No version bump or merge before acceptance.

### Product acceptance and operating constraints
Windows 10, RX 7800 XT 16 GiB, Xeon E5-2678 v3, 64 GiB RAM; target Qwen3.6-35B-A3B-UD-IQ2_M (~10.73 GiB). Previous user settings context 4096, output 512, threads 8, all GPU layers, Auto Vulkan. Verify real answer, token rate, GPU/VRAM, Stop, history and update; CI alone cannot prove physical GPU PASS. Product First: implement source changes, avoid redundant audits and cache rebuilds. Main unchanged, Draft preserved, CAS expected_sha force=false, no paid resources, preserve existing gates and caches. Re-read PR HEAD before writes. Do not restart completed work. No autonomous background worker execution assumed.

## Release hardening checkpoint — 2026-12-20

Current source safety changes: conventional auto-KV estimates are disabled for the full `qwen3` family until the selected model's exact hybrid/recurrent geometry is read from authoritative llama.cpp metadata. This is intentionally conservative: unknown state size is not a zero-byte allocation, and GPU placement is not automatically applied. Bounded GGUF tokenizer-array tests cover following scalar metadata and truncated input. Previous commit `0614a160` Fast [50616763707](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50616763707) and Production [50616763706](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50616763706) both PASS. New commit CI must be checked separately. Real Windows/Vulkan acceptance remains pending; do not claim a public release or bump the version until satisfied.


## User acceptance FAIL — visible worker console (2026-12-20)

User observed a black drm-stdio-local-worker.exe console over the desktop GUI. At source 963cbed6, Windows ResidentWorker::spawn lacked CREATE_NO_WINDOW. The hotfix adds Windows CommandExt::creation_flags(0x0800_0000) directly to the existing spawn before .spawn(); stdin/stdout pipes, stderr placement log, process lifetime and native worker binary inputs are unchanged. Static guard is included in existing desktop preflight; actual Windows visibility, generation, Stop and history still require a new Portable user run. No version bump, no release, no native/cache/gate changes. Product First 2.0 is documented in AGENTS.md and DEVELOPMENT_REGULATION.md; no manual duplicate CI runs.


## Product First 2.0 — iteration after console hotfix

Baseline e5abc0ea: [Fast 50618926245](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50618926245) Core Windows 71 s, browser 32 s, engineering 4 s; [Production 50618926333](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50618926333) desktop job 203 s (Cargo fetch desktop 22 s, native fetch 3 s, target restore 9 s, integration tests 16 s, executable build 60 s). Exact worker cache HIT; desktop exact EXE MISS, compiler cache 9 hits / 0 misses. Portable artifact 17363307711; real CPU GGUF, streaming, Stop, SQLite reopen, resident warm model reuse PASS in CI. Interactive no-console on Windows 10 and RX 7800 XT Vulkan remain NOT RUN.

New packet: restore exact Desktop EXE before fetching its Cargo sources/compiled target; skip those only on exact accepted EXE hit. Native build retains its own locked fetch on worker miss; eliminate unconditional redundant native fetch. Shared archive save occurs after required fetches. Native cache identities and accepted executable key expression unchanged; no gate or release scope change. Fast remains unchanged (71 s baseline, avoid cache invalidation for minor tweaks); no manual rerun. Actual timing improvement needs new CI evidence.

UI: continue latest saved reply after restart, preserve a typed draft, warn on insufficient continuation budget, copy projected reply consistently, retry original question rather than nested continuation prompt, project saved answer in history, avoid treating adjacent dollar currency amounts as inline TeX. Raw SQLite/history and native inference contracts unchanged. No version bump, Portable only.


## Primary product goal — one-click differential update (2026-12-20)

Owner corrected the priority: users must not download a full archive for each change. Existing updater was ZIP-only and GET releases/latest returned 404 (no stable Release). Previous fcfb360 Fast 50620608082 and Production 50620608100 both PASS. New protocol: stable immutable versioned release carries two EXEs, README and SHA256SUMS.txt with all three data-file hashes. Read manifest first, verify release asset digest, compare actual installed SHA-256, download only changed files, stage with local copies, verify entire inventory, replace only changed files, self-check and restart/rollback. Legacy ZIP fallback remains only for old release compatibility. CI stages individual files, uses unavoidable Actions artifact transport (not a nested distribution ZIP), publishes individual assets only under existing main release scope. No stable Release yet; existing ZIP-only applications require one-time bootstrap, and physical update acceptance remains pending. Candidate update channel requires explicit release decision; no Draft/main change or premature publication. No version bump until acceptance. Primary acceptance: changed app EXE downloads; unchanged worker is neither downloaded nor replaced; user data preserved, restart succeeds.
