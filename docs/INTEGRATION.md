# Core ↔ Design integration — MTS 0.2
PROPOSED joint review. [Contracts](contracts/CONTRACTS.md), [Visual architecture](visual/ARCHITECTURE.md), [Core architecture](core/ARCHITECTURE.md). Neither role may edit other domain without assigned scope. Contracts owner holds Rust DTO and generated TS; Core owns policy/operations/data/metrics, Platform Tauri/Windows/native process and WebView, Visual presentation/preferences/skin/layout. Fixtures clearly marked, not actual inference evidence. 
| Interface | Owner of semantics | Visual responsibility | Verification |
|---|---|---|---|
| Universal Command System | Core/Contracts | map approved command descriptors to controls, challenge UI, no arbitrary exec | T-OP |
| Sessions, streaming, status | Core | canonical snapshots/replay, show partial/unsaved/errors, cancel | T-CHAT/T-STREAM |
| Capabilities | engine adapter/Core | disable unsupported/unknown, reason visible | T-CROSS |
| Telemetry and budget | Core/Platform | subscribe/cadence/coalesce, local UI workload optimization only | T-UI/T-PERF |
| Settings | domain owner via Contracts | draft/validation/apply/revert, revision conflict, no active inference mutation | T-OP/T-UI |
| Notification Drawer/watchdog | Core diagnostics | display severity/source/status, action via policy, no second supervisor | T-WORKER/T-UI |
| Skin/layout | Visual | declarative .drmskin, Studio lazy, LKG, no arbitrary JS/CSS/network | T-UI |
## Visual scope and roadmap
VIS-BASE minimum console only. Preserve original epics from [ROADMAP](../ROADMAP.md) and [Visual architecture](visual/ARCHITECTURE.md) under VIS-FULL; decompose with Visual owner, not replace existing IDs:
| Epic | Scope / acceptance |
|---|---|
| VIS-01 | Visual Foundation: real components and two design reference comparisons, Playwright plus native where applicable |
| VIS-02 | Design System: Element/Effect Library, independent semantic color layers, Controlled Industrial Colors default/Semantic Minimalism alternative, states, contrast/DarkReader accessibility |
| VIS-03 | Skin Engine + Runtime: .drmskin schema/version/import/export, no arbitrary code, LKG |
| VIS-04 | Layout Engine: architecture grouping with editor merge sections, DnD/resize/nesting/grid/docking/undo and profiles |
| VIS-05 | Visual Auditor/Rule Editor/independent Validator, protected Core Rules, domain rule checks |
| VIS-06 | Performance Inspector, Invisible Optimization first, real comparative frame/CPU/GPU/RAM metrics |
| VIS-07 | Universal Settings SI-01…09: Classic Settings + Extended Editors; Skin Studio; Component Editor global/group/individual inheritance; Workspace Composer; Behavior Engine; Adaptive UI Performance; Notification Policy; Accessibility Layer; Configuration Manager. Basic/Advanced, profiles, export/import validation/recovery |
| VIS-08 | Integration/quality native WebView/IPC, accessibility/rollback, evidence and reference comparisons |
Notification Drawer B and future Expandable Console A; watchdog UI follows requested visual reference when available, not additional continuous service. CC-07 D Configurable Telemetry Cards; CC-08 D Configurable Panel System. Universal Command System is CC-10, not SI-01. Prototype location docs/visual/prototypes/. Development against design references with mandatory visual comparison. 
## Rendering plugin
Universal Adaptive Hybrid Rendering: one Visual plugin internally isolated modules, DOM/CSS/SVG baseline, optional canvas/OffscreenCanvas/worker paths only if supported and measured, no obligatory 3D/WebGL. Separate text stream/history/metrics states, virtualize history, bound Markdown processing, input priority, release editor subscriptions/resources; no heavy CPU/GPU contention with inference. Core read-only telemetry and advisory render budget per contract; Visual owns rendering decisions; only invisible optimizations automatic within approved settings, visible quality changes explicit. No second Resource Governor, no UI authority over model params.
Design conversation reports drmRender 0.1.0-alpha.1 Browser Edition, Chromium 144, 12/12 tests, three backends, 200 components and 48,000 updates (45,600 coalesced, 2,400 necessary), 18.3 ms saving and 1.51× vs direct DOM. These are author-reported browser prototype results, not independently reproduced, not native Tauri/GPU/LLM proof; OffscreenCanvas not verified. Source archive/logs not present in the reviewed GitHub tree; no native acceleration or superiority over React asserted. Determine packaging (built-in Visual module vs external DPS plugin) with Visual/Platform/Security; an external executable requires verified trust and applicable OS isolation before execution. VIS-REND independent tests compare same workload/build/reference, active real inference, TTFT/tokens/s, UI input/frame p95, CPU/GPU/RAM, visual diffs; include negative results and overhead of inspector. 
Joint review requires named Core, Visual, Contracts, Platform, Security reviewers, accepted contract version, evidence, conflicts and dispositions. Not complete until actual sign-offs.

## Reconciliation against published Visual handoff
Source: [Issue #2](https://github.com/dreamkinRU/drmLLMstudio/issues/2), reviewed 2026-12-09; this is Visual's documented handoff, not approval of this MTS revision. S11-09 supersedes its older unnumbered first-release statement; no first 0.x number assigned. Both product domains retain existing owners. No docs/visual or packages/visual edits in this Core change.

| ID | Decision in Issue #2 | Visual epic | MTS link |
|---|---|---|---|
| CC-01 | D — Hybrid Workspace | VIS-01/04 | REQ-027/046 |
| CC-02 | Universal Typography Engine (letter not recovered) | VIS-02/03 | REQ-027/046 |
| CC-03 | Universal Semantic Color Engine (letter not recovered) | VIS-02/03 | REQ-027/046 |
| CC-04 | A1.3 — architecture grouping + Section Composer | VIS-04 | REQ-027/046 |
| CC-05 | B — Notification Drawer | VIS-01/07 | REQ-028 |
| CC-06 | A — future Expandable Console; Watchdog follows owner reference | VIS-FUTURE | REQ-028 |
| CC-07 | D — Configurable Telemetry Cards | VIS-01/06 | REQ-028/048 |
| CC-08 | D — Configurable Panel System | VIS-04 | REQ-027/046 |
| CC-09 | UNRECOVERED — do not assign | — | — |
| CC-10 | D — Universal Command System | VIS-01/07 + PREP-03 | REQ-028 |

| ID | Decision in Issue #2 | Epic |
|---|---|---|
| SI-01 | Classic Settings + Extended Editors | VIS-07 |
| SI-02 | D — Universal Skin Studio | VIS-03/07 |
| SI-03 | D — Universal Component Editor (global/group/individual inheritance) | VIS-02/07 |
| SI-04 | D — Universal Workspace Composer (profiles) | VIS-04/07 |
| SI-05 | D — Universal Behavior Engine (profiles/global/local) | VIS-07 |
| SI-06 | D — Adaptive UI Performance Engine (automatic adaptation/manual overrides) | VIS-06/07 |
| SI-07 | D — Universal Notification Policy | VIS-07 |
| SI-08 | D — Universal Accessibility Layer | VIS-02/07/08 |
| SI-09 | D — Universal Configuration Manager (selective/full export, profiles, compatibility, restore) | VIS-03/07/08 |
| SI-10 | UNRECOVERED as separate approval; preview/Apply/Cancel/LKG already baseline requirements | — |

18 recovered decisions (9 CC, 9 SI); two unverified historical IDs. No additional product decision attributed to them. VIS-FUTURE is a future Visual scope label from Issue #2, not a blocking G3 task. Typography, semantic layers, independent panel scrolling and configurable cards/panels are in Visual scope. Settings inheritance resolution and exact .drmskin schema remain task-level specifications. Core consumes typed validated settings only. Native plugin packaging, artifact/source and independent reproduction remain pending.


## Alpha handoff: drmRender and drmEvolutionEngine (2026-12-09)
Published author reports: [drmRender](https://github.com/dreamkinRU/drmLLMstudio/issues/2#issuecomment-7535771290), [drmEvolutionEngine](https://github.com/dreamkinRU/drmLLMstudio/issues/2#issuecomment-7536058319). Archives not published in the reviewed repository; evidence is author-reported, not independently reproduced.

- drmRender: alpha TypeScript/ESM; tsc and Node 12/12 reported PASS. Browser 7-run median: direct DOM 54.3 ms, drmRender 36.0 ms (-33.7%), specialized batched baseline 25.0 ms (drmRender +44% slower). 48,000 snapshots, 95% coalesced, same final batch state; forced layout, GPU disabled, no frame-presentation/LLM proof. Worker loading NOT RUN, cache not connected to backend, calibration incomplete. Do not claim universal improvement. VIS-REND must compare optimized baseline and measure actual native/inference coexistence.
- drmEvolutionEngine: alpha TypeScript/ESM; tsc and Node 16/16 reported PASS, browser fixture PASS. Synthetic search 28.957→0.127 ms and repeat 26.635→0.098 ms, 7/7 wins, equal results; not application, render or inference acceleration. Host bridge, real resource metrics, hard isolation, durable storage and native acceptance OPEN. Cooperative cancellation and journal success/cleanup inconsistency explicitly reported; active snapshot is authoritative. Require crash-point tests, atomic CAS and reconciliation before durable auto-apply.
- Cross-domain conflict: Design report describes all registered subsystems and automatic adoption without manual confirmation. Core S08-10/manual optimization requires user-approved inference profiles and forbids hidden quality changes; security policy remains nonoverrideable. Proposed integration boundary (not a new approved product decision): automatic adoption only within explicitly delegated safe parameter scope, invisible Visual optimization or other previously authorized changes; protected inference settings, permissions, model selection/quantization and visible quality changes excluded until Owner resolves scope. Never auto-apply across domain ownership or run unauthorized experiments during inference. Evolution engine consumes existing optimizer/Resource Governor/Policy contracts, not parallel authorities. PREP-02 must reconcile automatic adoption policy; not a new G3 blocker unless included in First Console. No runtime permission inferred.
