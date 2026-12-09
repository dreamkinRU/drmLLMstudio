# Design implementation — working branch
Owner instruction: execute VIS-01…VIS-17 in branch `design`, independently. The 17 IDs are the chat decomposition, not a renumbering of ROADMAP VIS-01…08. Main and other branches are untouched.

Approved: no product version yet; .drmskin extension; prototypes in docs/visual/prototypes; adapt original references with visual comparison. Control Center: hybrid layout, architectural grouping with configurable merge, Controlled Industrial Colors / Semantic Minimalism, notification drawer, future expandable console/Watchdog, configurable panels and telemetry, universal commands. Settings: Classic Settings + Extended Editors; SI-02…09 D (skin/component/workspace/behavior/performance/notifications/accessibility/configuration). CC-09/SI-10 separately not verified. See #2.

Foundation: declarative schema v1, strict JSON allowlist, semantic palette, typography, workspace, notification filtering, behavior/render policy, component geometry, contrast and geometry rules, partial/full config export/import. No imported executable CSS/JS or external URLs. Core contrast floor 4.5, optional stricter custom threshold. Runtime and UI only; no Core/IPC/security changes.

Tests: 18 deterministic runtime checks executed against the same function bodies used to construct runtime.mjs in the connector execution environment. Node test file provided for independent re-run; desktop build, Playwright, native Tauri, screenshot comparison and hardware/LLM metrics not yet executed. Do not equate this with production acceptance.

The two original references were visually inspected: dark industrial shell, top status bar, left navigation, dense telemetry, work console, notification area, bottom terminal; Settings tabs, skin gallery and preview. Actual render comparison remains open. Missing Core contracts (inference, telemetry, writes, transaction persistence) must not be simulated as real.
