# AGENT-02 · Desktop / Visual — Chromium acceptance (2026-12-22)

This is candidate evidence, **not** release acceptance. Base is the exact head of [Draft PR #265](https://github.com/dreamkinRU/drmLLMstudio/pull/265), `4ad667768c36023c39a91618652dae803ce9527b`. Its source tree is identical to [PR #264](https://github.com/dreamkinRU/drmLLMstudio/pull/264) except added `apps/desktop/tests/chat-ux.test.mjs` and changed `packages/visual/tests/skin-engine.test.mjs`. PR #258's existing worker claim is not adopted; its test patch was reviewed separately.

## Observations

- Environment: Linux x86_64; Node 24.24.0, Python 3.12.16, Playwright 1.62.0, Chromium headless 131.0.6778.0 (`@sparticuz/chromium@131.0.1`, test-runner only, not a product dependency). Viewport 1440 × 900, DPR 1 for skin measurement; standalone also exercised 390 × 844.
- `npm ci`, `npm run build:browser-fixture`, `npm run build`: PASS. Desktop TS and Visual build gate (48 Visual, 12 drmRender, 16 drmEvolution tests) passed. 78 Desktop unit tests and 48 Visual unit tests independently passed. Import boundary PASS with existing `localStream.ts` allowlist only; strict zero exceptions is not claimed.
- **B01:** composition root injects ChatServices; standalone bundle contains neither `__TAURI_INTERNALS__` nor the native event listener command. No change to native adapters, native stream module, contracts or Core.
- **B02:** standalone Playwright scenario PASS, without a Tauri global, 20 → 40 → 45 history entries, owned session recovered on reload. Native model discovery/select, new session, send/stop and update/preview controls disabled. Fixture functions requiring native host reject rather than return a successful empty model/release list. Browser-only theme import/rollback works.
- **B03:** keyboard Apply previously lost focus because transient native `disabled` blurred it; guarded `aria-disabled` keeps keyboard focus, and DOM reconciliation preserves a focused input's identity and selection. Existing no-rebuild test initially failed due to two file input elements; only the locator was corrected. Its full rerun passed: import/reject invalid/rollback, selected session, unsent message, selected mock model and history preserved; no document/script reload and unchanged dist SHA-256. Native model process was NOT observed.
- **B04:** Desktop Playwright mocked-IPC scenario PASS, including early terminal, persisted-sequence ordering, duplicate/foreign stream events, cancellation request and terminal, reasoning-only reply, errors, history restore and footer telemetry. New regressions cover partial report on backend change, clearing last-generation telemetry on session switch and rejecting a foreign-session history page. Mock data is not hardware evidence.

## Measured skin latency

[Raw samples](skin-latency.json) (5 warmups excluded; 30 measured changes, click to expected CSS stable for three animation frames):
p50 **46.9 ms**, p95 **47.4 ms**, max **55.8 ms**, 0/30 above 100 ms. Headless Chromium only, idle synthetic host; **NOT_RUN for WebView2 under native generation**. [No-rebuild result and build hashes](skin-no-rebuild.json).

## Screenshots

These are actual Chromium captures, not approved design baselines.

- [Standalone history, visibly marked browser fixture](agent02-standalone-chat.png)
- [Standalone skin settings, focused input with selected text after Apply](agent02-standalone-skin.png)
- [Mocked native IPC streaming result (not real inference)](chat-stream-fixture.png)

## Reproduce

From repository root, run:

```sh
(cd apps/desktop && npm ci && npm run build:browser-fixture && npm run build)
node --test apps/desktop/tests/*.test.mjs
node --test packages/visual/tests/*.test.mjs
node scripts/check-no-tauri-imports.mjs
export CHROMIUM_PATH=/path/to/chromium
export DRM_VISUAL_EVIDENCE=/path/to/evidence
python packages/visual/tests/standalone-browser.py
python packages/visual/tests/desktop-browser.py
python packages/visual/tests/skin-no-rebuild.py
python packages/visual/tests/skin-latency.py
git diff --check
```

## Windows/WebView2 independent checklist — NOT_RUN

Use the merged candidate SHA and existing portable installation on the physical Windows 10 / RX 7800 XT machine. Preserve user data; use a test session and a trusted GGUF.

1. Launch Desktop normally (no fixture marker); confirm real Core status, list and select GGUF, create two sessions A/B, generate in each; reopen and paginate history after relaunch.
2. Stream a reasoning-capable model, verify partial reasoning and final answer, duplicate/late output ignored, Stop requested vs terminal, actionable failure and next Send; no previous-session answer or generation metrics when switching sessions.
3. Validate status bar against the actual native reports: selected settings are not measured values, device/backend and token metrics do not carry across fallback or sessions, RAM/VRAM semantics are explicit.
4. During active native generation apply and restore themes repeatedly (5 warmups, >=30 measured changes); record click-to-stable CSS p50/p95/max, failures, document identity and model process identity, verify no new GGUF load/restart and uninterrupted chat. Target <=100 ms; do not infer from Chromium. Check failed imports leave active theme & draft intact; keyboard focus/caret, session and unsent prompt survive.
5. Check native updater/preview/file-export behaviors remain available; use safe non-mutating check unless update authorized. Verify WebView2 at 100%, 125%, 150% scaling, narrow window and keyboard navigation.

No Rust/native worker, CI, updater backend, shared contracts, main, release or approved design baseline changed. Keep candidate Draft until independent review and exact-head CI.
