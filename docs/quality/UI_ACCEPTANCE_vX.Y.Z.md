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

## 2. Acceptance matrix

| # | Criterion | Required evidence | Status / direct link |
|---|---|---|---|
| 1 | drmAIcu-style chat: glass message cards and bottom composer | `.chat-message.assistant` glass style; `.chat-composer-dock` inside workspace at desktop and 390px; streamed answer remains readable | NOT RUN |
| 2 | Collapsible sections on Центр управления | Timers and Skins toggle `aria-expanded`, content unmount/remount, state restored; browser screenshot | NOT RUN |
| 3 | Mini-skin live meters and theme-change motion | Seven live-meter previews use snapshot values or «—»; preset apply preserves user motion preference; `prefers-reduced-motion: reduce` computes zero animation/transition | NOT RUN |
| 4 | Contrast audit of all seven presets and auto-fix note | `runPresetRules()` covers 7/7 and weakest pair; low-contrast draft produces measured advisory HEX without mutating palette; unit and UI evidence | NOT RUN |
| 5 | Command palette grouped by category | Ctrl+K opens four groups; query filters category/command; existing commands still execute | NOT RUN |
| 6 | Notification drawer level filters | ALL/INFO/WARNING/ERROR filter policy-visible events without changing the badge policy set | NOT RUN |
| 7 | «Диалоги» pagination with virtual scroll | 25 cursor pages × 20 = 500 records; bounded DOM; scroll renders record 499; selection works; 5000-record component boundary test | NOT RUN |
| 8 | Settings dark code blocks and metrics in preview | Real `<pre>` sample and two metric cards use palette colors; metrics are snapshot values or «—», never demo telemetry | NOT RUN |
| 9 | Mobile 390px across all pages | Chat, Overview, all eight Settings tabs, palette and notification drawer have no document-level horizontal overflow | NOT RUN |
| 10 | Updated UI acceptance document | This template contains exact commands, candidate screenshot links, native/evidence boundaries and owner sign-off | NOT RUN |

## 3. Automated candidate checks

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

## 4. Candidate screenshots

These links become valid only after the corresponding images are added to the evidence package. They are candidates, not approved baselines.

| Scenario | Candidate image | Status |
|---|---|---|
| Glass chat and bottom composer | [chat](../visual/prototypes/s08-12/s08-12-chat-glass.png) | NOT RUN |
| Collapsed dashboard section | [collapsible](../visual/prototypes/s08-12/s08-12-collapsible.png) | NOT RUN |
| Grouped command palette | [palette](../visual/prototypes/s08-12/s08-12-command-palette.png) | NOT RUN |
| Notification level filter | [notifications](../visual/prototypes/s08-12/s08-12-notification-filter.png) | NOT RUN |
| Virtualized 500-dialog list | [dialogs](../visual/prototypes/s08-12/s08-12-dialogs-virtual.png) | NOT RUN |
| Settings code/metric preview | [preview](../visual/prototypes/s08-12/s08-12-settings-preview.png) | NOT RUN |
| Seven-preset contrast report | [contrast](../visual/prototypes/s08-12/s08-12-contrast-presets.png) | NOT RUN |
| Motion-mode skin preview | [motion](../visual/prototypes/s08-12/s08-12-skin-motion.png) | NOT RUN |
| Mobile chat 390px | [mobile chat](../visual/prototypes/s08-12/s08-12-mobile-chat-390.png) | NOT RUN |
| Mobile overview 390px | [mobile overview](../visual/prototypes/s08-12/s08-12-mobile-overview-390.png) | NOT RUN |
| Mobile settings 390px | [mobile settings](../visual/prototypes/s08-12/s08-12-mobile-settings-390.png) | NOT RUN |

## 5. Native and independent acceptance

| Gate | Status / evidence |
|---|---|
| Physical Windows 10 WebView2 run and visual comparison with owner references | NOT RUN |
| Real model generation, live RAM/VRAM meters and native Performance Inspector | NOT RUN |
| Forced-colors and reduced-motion check on physical WebView2 | NOT RUN |
| Independent review and owner acceptance | NOT RUN |
| Merge/publish permission and post-merge `main` verification | NOT RUN |

Record failures with the first causal log, exact SHA and screenshot. Do not replace missing values with zeros or mark `SKIPPED`/`NOT RUN` as PASS. Rollback is a focused revert of the exact Head commit followed by the same applicable browser and native checks.
