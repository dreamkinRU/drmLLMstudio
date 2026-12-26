# Design implementation — рабочая ветка

Инструкция владельца: выполнить VIS-01…VIS-17 в ветке `design`, независимо. 17 IDs — это chat decomposition, не перенумерация ROADMAP VIS-01…08. Main и другие ветки не тронуты.

Approved: нет product version пока; .drmskin extension; prototypes в docs/visual/prototypes; адаптировать original references с visual comparison. Control Center: hybrid layout, architectural grouping с configurable merge, Controlled Industrial Colors / Semantic Minimalism, notification drawer, future expandable console/Watchdog, configurable panels и telemetry, universal commands. Settings: Classic Settings + Extended Editors; SI-02…09 D (skin/component/workspace/behavior/performance/notifications/accessibility/configuration). CC-09/SI-10 отдельно не verified. См. #2.

Foundation: declarative schema v1, strict JSON allowlist, semantic palette, typography, workspace, notification filtering, behavior/render policy, component geometry, contrast и geometry rules, partial/full config export/import. Нет imported executable CSS/JS или external URLs. Core contrast floor 4.5, опциональный более строгий custom threshold. Только Runtime и UI; нет Core/IPC/security changes.

Tests: 18 deterministic runtime checks executed против тех же function bodies, используемых для построения runtime.mjs в connector execution environment. Node test file предоставлен для independent re-run; desktop build, Playwright, native Tauri, screenshot comparison и hardware/LLM metrics ещё не executed. Не приравнивать это к production acceptance.

Два original references были визуально inspected: dark industrial shell, top status bar, left navigation, dense telemetry, work console, notification area, bottom terminal; Settings tabs, skin gallery и preview. Фактическое render comparison остаётся открытым. Отсутствующие Core contracts (inference, telemetry, writes, transaction persistence) не должны симулироваться как реальные.
