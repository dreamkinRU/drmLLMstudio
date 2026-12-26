# Core ↔ Design integration — MTS 0.2

**PROPOSED** joint review. [Contracts](contracts/CONTRACTS.md), [Visual architecture](visual/ARCHITECTURE.md), [Core architecture](core/ARCHITECTURE.md). Ни одна role не может редактировать другой домен без assigned scope. Contracts owner держит Rust DTO и generated TS; Core владеет policy/operations/data/metrics, Platform — Tauri/Windows/native process и WebView, Visual — presentation/preferences/skin/layout. Fixtures явно marked и не являются actual inference evidence.

| Интерфейс | Владелец семантики | Обязанности Visual | Проверка |
|---|---|---|---|
| Universal Command System | Core/Contracts | Mapping approved command descriptors в controls, challenge UI, без arbitrary exec | T-OP |
| Sessions, streaming, status | Core | Canonical snapshots/replay, показ partial/unsaved/errors, cancel | T-CHAT/T-STREAM |
| Capabilities | engine adapter/Core | Disable unsupported/unknown, причина видима | T-CROSS |
| Telemetry и budget | Core/Platform | Subscribe/cadence/coalesce, только local UI workload optimization | T-UI/T-PERF |
| Settings | domain owner via Contracts | Draft/validation/apply/revert, revision conflict, без mutation active inference | T-OP/T-UI |
| Notification Drawer/watchdog | Core diagnostics | Отображение severity/source/status, action через policy, без второго supervisor | T-WORKER/T-UI |
| Skin/layout | Visual | Declarative `.drmskin`, Studio lazy, LKG, без arbitrary JS/CSS/network | T-UI |

## Visual scope и roadmap

VIS-BASE — только minimum console. Сохранить original epics из [ROADMAP](../ROADMAP.md) и [Visual architecture](visual/ARCHITECTURE.md) под VIS-FULL; decompose с Visual owner, не заменяя существующие IDs:

| Эпик | Область / приёмка |
|---|---|
| VIS-01 | Visual Foundation: реальные components и два design reference comparisons, Playwright плюс native где применимо |
| VIS-02 | Design System: Element/Effect Library, независимые semantic color layers, Controlled Industrial Colors default/Semantic Minimalism alternative, states, contrast/DarkReader accessibility |
| VIS-03 | Skin Engine + Runtime: `.drmskin` schema/version/import/export, без arbitrary code, LKG |
| VIS-04 | Layout Engine: architecture grouping с editor merge sections, DnD/resize/nesting/grid/docking/undo и profiles |
| VIS-05 | Visual Auditor/Rule Editor/independent Validator, protected Core Rules, domain rule checks |
| VIS-06 | Performance Inspector, Invisible Optimization first, реальные comparative frame/CPU/GPU/RAM metrics |
| VIS-07 | Universal Settings SI-01…09: Classic Settings + Extended Editors; Skin Studio; Component Editor global/group/individual inheritance; Workspace Composer; Behavior Engine; Adaptive UI Performance; Notification Policy; Accessibility Layer; Configuration Manager. Basic/Advanced, profiles, export/import validation/recovery |
| VIS-08 | Integration/quality native WebView/IPC, accessibility/rollback, evidence и reference comparisons |

Notification Drawer B и будущий Expandable Console A; watchdog UI следует requested visual reference когда доступен, а не дополнительному continuous service. CC-07 D — Configurable Telemetry Cards; CC-08 D — Configurable Panel System. Universal Command System — это CC-10, не SI-01. Prototype location: `docs/visual/prototypes/`. Разработка против design references с обязательным visual comparison.

## Rendering plugin

Universal Adaptive Hybrid Rendering: один Visual plugin с internally isolated modules, DOM/CSS/SVG baseline, optional canvas/OffscreenCanvas/worker paths только если supported и measured, без obligatory 3D/WebGL. Отдельные text stream/history/metrics states, virtualize history, bound Markdown processing, input priority, release editor subscriptions/resources; нет heavy CPU/GPU contention с inference. Core предоставляет read-only telemetry и advisory render budget по contract; Visual владеет rendering decisions; автоматические только invisible optimizations в approved settings, visible quality changes явные. Нет второго Resource Governor и UI authority над model params.

Design conversation сообщает о drmRender 0.1.0-alpha.1 Browser Edition, Chromium 144, 12/12 tests, трёх backends, 200 components и 48 000 updates (45 600 coalesced, 2 400 necessary), экономии 18.3 ms и 1.51× против direct DOM. Это author-reported browser prototype results, не independently reproduced и не native Tauri/GPU/LLM proof; OffscreenCanvas не проверен. Source archive/logs отсутствуют в reviewed GitHub tree; native acceleration или superiority над React не утверждаются. Packaging (built-in Visual module vs external DPS plugin) определить с Visual/Platform/Security; external executable требует verified trust и применимой OS isolation до execution. VIS-REND independent tests сравнивают одинаковые workload/build/reference, active real inference, TTFT/tokens/s, UI input/frame p95, CPU/GPU/RAM, visual diffs; включают negative results и overhead inspector.

Joint review требует named Core, Visual, Contracts, Platform, Security reviewers, accepted contract version, evidence, conflicts и dispositions. Он не complete до фактических sign-offs.

## Reconciliation против published Visual handoff

Source: [Issue #2](https://github.com/dreamkinRU/drmLLMstudio/issues/2), reviewed 2026-12-09; это documented handoff Visual, не approval данной MTS revision. S11-09 supersedes его более старое unnumbered first-release statement; первый 0.x номер не assigned. Оба product domains сохраняют существующих owners. В этом Core change правок `docs/visual` или `packages/visual` нет.

| ID | Decision в Issue #2 | Visual epic | MTS link |
|---|---|---|---|
| CC-01 | D — Hybrid Workspace | VIS-01/04 | REQ-027/046 |
| CC-02 | Universal Typography Engine (letter not recovered) | VIS-02/03 | REQ-027/046 |
| CC-03 | Universal Semantic Color Engine (letter not recovered) | VIS-02/03 | REQ-027/046 |
| CC-04 | A1.3 — architecture grouping + Section Composer | VIS-04 | REQ-027/046 |
| CC-05 | B — Notification Drawer | VIS-01/07 | REQ-028 |
| CC-06 | A — future Expandable Console; Watchdog следует owner reference | VIS-FUTURE | REQ-028 |
| CC-07 | D — Configurable Telemetry Cards | VIS-01/06 | REQ-028/048 |
| CC-08 | D — Configurable Panel System | VIS-04 | REQ-027/046 |
| CC-09 | UNRECOVERED — не назначать | — | — |
| CC-10 | D — Universal Command System | VIS-01/07 + PREP-03 | REQ-028 |

| ID | Decision в Issue #2 | Epic |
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
| SI-10 | UNRECOVERED как отдельное approval; preview/Apply/Cancel/LKG уже baseline requirements | — |

Восстановлено 18 decisions (9 CC, 9 SI); два historical IDs не проверены. Дополнительных product decisions им не приписывается. VIS-FUTURE — будущая Visual scope label из Issue #2, не blocking G3 task. Typography, semantic layers, independent panel scrolling и configurable cards/panels входят в Visual scope. Settings inheritance resolution и точная `.drmskin` schema остаются task-level specifications. Core consumes только типизированные validated settings. Native plugin packaging, artifact/source и independent reproduction ожидаются.

## Alpha handoff: drmRender и drmEvolutionEngine (2026-12-09)

Published author reports: [drmRender](https://github.com/dreamkinRU/drmLLMstudio/issues/2#issuecomment-7535771290), [drmEvolutionEngine](https://github.com/dreamkinRU/drmLLMstudio/issues/2#issuecomment-7536058319). Archives не published в reviewed repository; evidence author-reported, не independently reproduced.

- **drmRender:** alpha TypeScript/ESM; tsc и Node 12/12 reported PASS. Browser 7-run median: direct DOM 54.3 ms, drmRender 36.0 ms (−33.7%), specialized batched baseline 25.0 ms (drmRender на 44% медленнее). 48 000 snapshots, 95% coalesced, одинаковое final batch state; forced layout, GPU disabled, нет frame-presentation/LLM proof. Worker loading **NOT RUN**, cache не connected к backend, calibration incomplete. Universal improvement не утверждать. VIS-REND должен сравнить optimized baseline и измерить фактическое native/inference coexistence.
- **drmEvolutionEngine:** alpha TypeScript/ESM; tsc и Node 16/16 reported PASS, browser fixture PASS. Synthetic search 28.957→0.127 ms и repeat 26.635→0.098 ms, 7/7 wins, равные results; это не application, render или inference acceleration. Host bridge, real resource metrics, hard isolation, durable storage и native acceptance **OPEN**. Cooperative cancellation и journal success/cleanup inconsistency explicitly reported; active snapshot authoritative. До durable auto-apply требуются crash-point tests, atomic CAS и reconciliation.
- **Cross-domain conflict:** Design report описывает все registered subsystems и automatic adoption без manual confirmation. Core S08-10/manual optimization требует user-approved inference profiles и запрещает hidden quality changes; security policy remains nonoverrideable. Предлагаемая integration boundary (не новое approved product decision): automatic adoption только внутри explicitly delegated safe parameter scope, invisible Visual optimization или других ранее authorized changes; protected inference settings, permissions, model selection/quantization и visible quality changes исключены, пока Owner не resolve scope. Никогда не auto-apply через domain ownership и не запускать unauthorized experiments during inference. Evolution engine consumes существующие optimizer/Resource Governor/Policy contracts, а не parallel authorities. PREP-02 должен reconcile automatic adoption policy; это не новый G3 blocker, если не включено в First Console. Runtime permission не следует.
