# Acceptance and evidence — MTS 0.2
Gate acceptance remains separate from individual test results. [Tasks](../product/TASKS.md) · [Requirements](../REQUIREMENTS.md) · [G0](G0_REVIEW.md).
| Gate | Mandatory result |
|---|---|
| G0 | Accepted MTS/decision index, named roles, joint contracts, applicable rule crosswalk, DAG and evidence/permission plan; closure record |
| G1 | Actual Core bootstrap/storage/policy/resources/fitness, no model boot, contract compile/generation |
| G2 | Verified binary and applicable isolation before execution; fixed reference model native smoke/load/cancel/unload, baseline evidence; no user API |
| G3 | CHAT-06 ready, actual Tauri user chat, durable prompt/context/snapshot/history, reconnect/cancel/fault tests, native baseline and UI responsiveness |
| G4 | G3 + all declared G4 requirements including model discovery/catalog/download, verified packages and QA-02 cross-engine (G4-CLOSE), no unsupported claims |
| G5 | G4 + measured profiles/quality regression, simulator calibration, approved optimization; renderer evidence if claimed |
| G6 | All required full-platform scope tasks, independent security/recovery, migrations and release acceptance |
Each gate requires all applicable mandatory REQ/test cases, previous applicable gates, no critical safety blocker, documented scope and owner acceptance. A test family is not a gate. For a partial 0.x scope, record specific applicable subset without claiming full later gate.

For Lightweight and Standard task closure, use only the applicable scoped checks and do not claim G0–G6 closure. The complete gate/evidence packet remains mandatory for Strict release and security changes; critical security independently blocks regardless of task label.
## Test families
| ID | Cases / stages |
|---|---|
| T-ARCH | G0 doc/contract review; G1 actual compile/dependency fitness, no mandatory model, owner boundaries |
| T-OP | Policy/confirmation challenge, replay/revision/expiry/duplicate, typed errors, cancellation race, settings validation |
| T-WORKER | Actual owned worker lifecycle, OOM, hanging/cancel/cleanup, health, no foreign process kill |
| T-WIRE | Handshake, bad lengths/UTF8, malformed/truncated/duplicate frame, bounded control priority, fuzz |
| T-STREAM | UI slow/reconnect/snapshot barrier/epoch, duplicate/gap/terminal, aggregate bounds and slow storage |
| T-DB | Durable prompt/atomic effects, watermarks, migrations, crash, disk-full, restore |
| T-CHAT | G2 fixed engineering smoke; G3 user path context/profile/tokenizer/template/history/cancel |
| T-MODEL | Actual opened artifact identity, reparse/replacement/mutation, malformed metadata, no auto mutation, download resume |
| T-RES | Atomic reservation/races/OOM, observed vs estimated vs enforced, release |
| T-PERF | Pinned paired native/UI baselines, TTFT/pre/decode, CPU/GPU/RAM/VRAM, quality regression |
| T-UI | Native Tauri/WebView2, screenshots vs approved baseline, input/frame latency, keyboard/accessibility, studio scopes |
| T-ISO | Verified backend token/job/ACL/handles, deny file/network/process, positive access, GPU, no downgrade |
| T-SUPPLY | Exact executable/dependency provenance, signature/manifest/hash, staging, revocation freshness |
| T-CROSS | Applicable engine capability parity and independent real baselines |
| T-PLUGIN | DPS package trust, permissions, unsigned dev fail closed, lifecycle and rollback |
| T-REC | Independent recovery, real restore in separate location, corrupted backup, journal and migration faults |
| T-CI | DAG/traceability, scope gates, required checks, independent reviewer, no false PASS |
| T-DOM | Provider routing/policy/vault, prompt revisions, usage/quota, unknown cost/outcome |
| T-REL | Install/launch/update/uninstall per advertised scope, migration/backup/rollback, verified artifact and OS matrix |
## Reference suite and measurements
Owner hardware passport (CPU exact model/flags/topology, RAM, GPU/driver/VRAM, PCIe, disk/OS/WebView2). REF-BASE before G2: small verified artifact, license/revision/hash/tokenizer/chat template/fixed prompt/profile, expected capability, native executable and isolation. LLM-05 records paired native baseline before G3. OPT-01 later expands small/medium/large Dense/MoE/long-context sets, use existing models where feasible. Version manifests, never rewrite historical results when replacing model. 
Before measurement fix workload and comparability: model/build/backend/context/seed/samplers/token/template, cache cold/warm, warm-up, sample size/repetitions, thermal/power/other load, process boundary, observation window and CPU normalization (total system capacity vs per-core), RAM working set/private/commit and shared pages distinction, VRAM metric source, timing clock. Report median and p50/p95/p99 where enough samples, sample count, spread and raw data, outliers with reasons, confidence/tolerance chosen before results; no cherry-picking. TTFT end-to-end vs engine first token separately; prefill/decode, load/unload, errors, frame and input latency, disk IO, peak/steady memory; compare native same workload, same output-quality constraints. Quant/Cache/speculation comparisons separately verify quality, not just speed. No universal deterministic output claim. 
Proposed target budgets, NOT measured or accepted release thresholds: Core idle ≤30 MiB; full app incl WebView idle ≤150 MiB; idle CPU ≤0.5% (definition required); cold start ≤1s, warm ≤500ms; IPC p95≤5ms short command; 60 FPS active interaction (idle not continuously render); inference overhead ≤2% against comparable native. Validate feasibility and agree thresholds before making gates. 
## Release Scope Manifest (each 0.x and v1.0)
Fields: proposed release ID, commit/build hash, signed/verified artifact inventory and dependency manifest/SBOM, advertised supported OS/driver/hardware matrix, included/excluded capabilities, REQ/task/case IDs, mandatory gate subset, security risk dispositions, license/known limitations, installation/launch/uninstallation tests, update/migration/backup/restore/rollback as applicable, compatibility and user data preservation, independent reviewer evidence, Owner release decision. Early release need not include full DPS/drmRecovery, but minimum data consistency, trust/installation and applicable safety never waived. Unavailable mandatory evidence blocks release; remove scope with explicit owner decision, not false PASS. 
## Local runner
First runs manual or verified pinned test package under limited account; verify exact source/build, test workspace/cleanup, no prod secrets, limited network, explicit consent, no arbitrary PR. Before runner automation: security review of credentials, event trust, workflow pinning, permission scopes, isolation/network and teardown. No persistent public PR runner on owner's PC by default. CI scope-based plus required global checks; cannot skip applicable dependent tests.
## Evidence
PASS only actual check, FAIL, NOT RUN, UNAVAILABLE, PARTIAL, NOT APPLICABLE with reason; STALE freshness distinct. Every case links commit/artefact, test version, environment, commands, raw logs, expected threshold, result and reviewer. Critical security independently blocks. Deterministic fault injection in temporary data only, no production hooks; test slow UI/storage, disk full, IPC/cancel races, process crash, OOM, driver failure, invalid signatures/ACL, migration and restore. Full native Windows user-chat, GPU/AppContainer/MXC/renderer/quality acceptance remains unconfirmed.

## Engineering review integration evidence (2026-12-09)
PRs #22, #21, #23, #14, #20 and #24 are merged. Individual candidate checks: [Core #20](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48368323526), [Windows Desktop #20](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48368323422), [Web Lite #22](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48368315031). Workspace tests, runtime smoke, native integration tests and executable self-check passed on their respective candidate revisions. This is PARTIAL evidence, not G3 closure or proof of a combined final-main run. Actual Tauri user chat, native baseline, responsiveness and remaining mandatory cases require separate evidence and owner acceptance. Preserve a v1 database backup before migration when rollback to a v1 binary is required.
