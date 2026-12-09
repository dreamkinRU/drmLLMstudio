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
| VIS-07 | Universal Settings SI-01…09: Command System; Skin Studio; Component Editor global/group/individual inheritance; Workspace Composer; Behavior Engine; Adaptive UI Performance; Notification Policy; Accessibility Layer; Configuration Manager. Basic/Advanced, profiles, export/import validation/recovery |
| VIS-08 | Integration/quality native WebView/IPC, accessibility/rollback, evidence and reference comparisons |
Notification Drawer B and future Expandable Console A; watchdog UI follows requested visual reference when available, not additional continuous service. CC-07/08 D recorded in Design discussion; precise underlying requirements must be reconciled by Visual (do not invent labels). Prototype location docs/visual/prototypes/. Development against design references with mandatory visual comparison. 
## Rendering plugin
Universal Adaptive Hybrid Rendering: one Visual plugin internally isolated modules, DOM/CSS/SVG baseline, optional canvas/OffscreenCanvas/worker paths only if supported and measured, no obligatory 3D/WebGL. Separate text stream/history/metrics states, virtualize history, bound Markdown processing, input priority, release editor subscriptions/resources; no heavy CPU/GPU contention with inference. Core read-only telemetry and advisory render budget per contract; Visual owns rendering decisions; only invisible optimizations automatic within approved settings, visible quality changes explicit. No second Resource Governor, no UI authority over model params.
Renderer source artifact/revision/test logs not verified in this PR. 12 claimed tests are UNVERIFIED, not PASS; no universal superiority or measured gains asserted. Determine packaging (built-in Visual module vs external DPS plugin) with Visual/Platform/Security; an external executable requires verified trust and applicable OS isolation before execution. VIS-REND independent tests compare same workload/build/reference, active real inference, TTFT/tokens/s, UI input/frame p95, CPU/GPU/RAM, visual diffs; include negative results and overhead of inspector. 
Joint review requires named Core, Visual, Contracts, Platform, Security reviewers, accepted contract version, evidence, conflicts and dispositions. Not complete until actual sign-offs.