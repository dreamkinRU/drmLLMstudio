# UI acceptance drmLLMstudio vX.Y.Z — S08-12 refinement template

**Status: NOT RUN. Template only. Replace every NOT RUN with direct evidence; never infer PASS from this document.**

## 1. Candidate identity

| Field | Required value |
|---|---|
| Release / source commit / PR | NOT RUN |
| Base and exact Head SHA | NOT RUN |
| Desktop executable SHA-256 | NOT RUN |
| OS / WebView2 Runtime | NOT RUN |
| Viewport / DPI / Windows theme | NOT RUN |
| Tester and independent reviewer | NOT RUN |
| Test date UTC / evidence store | NOT RUN |

Chromium React fixtures and screenshots are synthetic candidates, not Tauri, WebView2, native telemetry, GPU, or physical Windows acceptance. Candidate images must not overwrite an approved visual baseline.

## 2. drmAIcu reference targets

- [Project Control Center](../visual/references/etalon-01-project-control-center.png) — dashboard metrics, timers, skins and console layout.
- [Settings Interface](../visual/references/etalon-02-settings-interface.png) — settings surfaces and code/metric presentation.
- [Reference notes and limitations](../visual/references/README.md) — provenance and approved-use boundaries.

These references are comparison targets, not permission to overwrite them with candidate screenshots. Record every visual difference and obtain owner acceptance before promoting a candidate to a baseline.

## 3. Acceptance matrix

| # | Criterion | Required evidence | Status / direct link |
|---|---|---|---|
| 1 | drmAIcu-style chat: glass message cards and bottom composer | `.chat-message.assistant` glass style; `.chat-composer-dock` inside workspace at desktop and 390px; streamed answer remains readable | NOT RUN |
| 2 | Collapsible sections on Центр управления | Timers and Skins toggle `aria-expanded`, content unmount/remount, state restored; browser screenshot | NOT RUN |
| 3 | Glass dashboard: metrics, timers, skins and console | Seven overview metrics, both collapsible sections and console are visible and usable; `.panel`, `.metric` and `.sidebar` retain bounded glass surfaces without document overflow | NOT RUN |
| 4 | Mini-skin live meters and theme-change motion | Seven live-meter previews use snapshot values or «—»; preset apply preserves motion preference; `.panel`, `.metric` and `.sidebar` compute color/shadow transitions only in motion mode; reduced-motion and economy compute zero animation/transition; before/after screenshots | NOT RUN |
| 5 | Contrast audit of all seven presets and auto-fix note | `runPresetRules()` covers 7/7 and weakest pair; low-contrast draft produces measured advisory HEX without mutating palette; unit and UI evidence | NOT RUN |
| 6 | Command palette grouped by category | Ctrl+K opens four groups; query filters category/command; existing commands still execute | NOT RUN |
| 7 | Notification drawer level filters | ALL/INFO/WARNING/ERROR filter policy-visible events without changing the badge policy set | NOT RUN |
| 8 | «Диалоги» pagination with virtual scroll | 25 cursor pages × 20 = 500 records; bounded DOM; scroll renders record 499; selection works; 5000-record component boundary test | NOT RUN |
| 9 | Unified glass code blocks and metrics | Real reply `<pre>`, Settings preview and `.native-metrics` use monospace, `panel` background, `line` border, `radius` rounding and bounded overflow; two metric cards use snapshot values or «—», never demo telemetry | NOT RUN |
| 10 | Mobile 390px across all pages | Chat, Overview, all eight Settings tabs, palette and notification drawer have no document-level horizontal overflow | NOT RUN |
| 11 | Updated UI acceptance document | This template contains drmAIcu references, exact commands, candidate screenshot links, native/evidence boundaries and owner sign-off | NOT RUN |

## 4. Automated candidate checks

Run from the repository root on the exact Head SHA:

```bash
cd apps/desktop && npm run build
cd ../..
node --test apps/desktop/tests/workspace-primitives.test.mjs
node --test apps/desktop/tests/skin-selection.test.mjs apps/desktop/tests/skin-profile-restore.test.mjs
node --test packages/visual/tests/preset-audit.test.mjs packages/visual/tests/skin-profiles.test.mjs packages/visual/tests/runtime.test.mjs
python3 -m py_compile packages/visual/tests/desktop-browser.py
python3 packages/visual/tests/desktop-browser.py
```

| Check | Result | Exact run/log/link |
|---|---|---|
| Frontend TypeScript + Visual unit gates + skin build | NOT RUN | NOT RUN |
| Workspace primitives: 5000-record bounded DOM and collapsible states | NOT RUN | NOT RUN |
| Skin selection/restore and preserved motion preference | NOT RUN | NOT RUN |
| Seven-preset runRules and negative auto-fix tests | NOT RUN | NOT RUN |
| Expanded desktop Playwright fixture | NOT RUN | NOT RUN |
| Markdown links / `git diff --check` / classifier | NOT RUN | NOT RUN |

## 5. Candidate screenshots

These links become valid only after the corresponding images are added to the evidence package. They are candidates, not approved baselines.

| Scenario | Candidate image | Status |
|---|---|---|
| Glass chat and bottom composer | [chat](../visual/prototypes/s08-12/s08-12-chat-glass.png) | NOT RUN |
| Collapsed dashboard section | [collapsible](../visual/prototypes/s08-12/s08-12-collapsible.png) | NOT RUN |
| Grouped command palette | [palette](../visual/prototypes/s08-12/s08-12-command-palette.png) | NOT RUN |
| Notification level filter | [notifications](../visual/prototypes/s08-12/s08-12-notification-filter.png) | NOT RUN |
| Virtualized 500-dialog list | [dialogs](../visual/prototypes/s08-12/s08-12-dialogs-virtual.png) | NOT RUN |
| Settings code/metric preview | [preview](../visual/prototypes/s08-12/s08-12-settings-preview.png) | NOT RUN |
| Settings glass code block | [settings code](../visual/prototypes/s08-12/s08-12-settings-code-glass.png) | NOT RUN |
| Seven-preset contrast report | [contrast](../visual/prototypes/s08-12/s08-12-contrast-presets.png) | NOT RUN |
| Motion-mode skin preview | [motion](../visual/prototypes/s08-12/s08-12-skin-motion.png) | NOT RUN |
| Glass dashboard before theme change | [before](../visual/prototypes/s08-12/s08-12-theme-before.png) | NOT RUN |
| Glass dashboard after theme change | [after](../visual/prototypes/s08-12/s08-12-theme-after.png) | NOT RUN |
| Economy dashboard without motion/glass | [economy](../visual/prototypes/s08-12/s08-12-theme-economy.png) | NOT RUN |
| Reply glass code block | [reply code](../visual/prototypes/s08-12/s08-12-reply-code-glass.png) | NOT RUN |
| Native metrics glass code block | [native metrics](../visual/prototypes/s08-12/s08-12-native-metrics-glass.png) | NOT RUN |
| Mobile chat 390px | [mobile chat](../visual/prototypes/s08-12/s08-12-mobile-chat-390.png) | NOT RUN |
| Mobile overview 390px | [mobile overview](../visual/prototypes/s08-12/s08-12-mobile-overview-390.png) | NOT RUN |
| Mobile settings 390px | [mobile settings](../visual/prototypes/s08-12/s08-12-mobile-settings-390.png) | NOT RUN |

## 6. Native and independent acceptance

| Gate | Status / evidence |
|---|---|
| Physical Windows 10 WebView2 run and visual comparison with owner references | NOT RUN |
| Real model generation, live RAM/VRAM meters and native Performance Inspector | NOT RUN |
| Forced-colors and reduced-motion check on physical WebView2 | NOT RUN |
| Independent review and owner acceptance | NOT RUN |
| Merge/publish permission and post-merge `main` verification | NOT RUN |

Record failures with the first causal log, exact SHA and screenshot. Do not replace missing values with zeros or mark `SKIPPED`/`NOT RUN` as PASS. Rollback is a focused revert of the exact Head commit followed by the same applicable browser and native checks.
