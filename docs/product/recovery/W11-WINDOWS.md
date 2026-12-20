# W1.1 — Windows / WebView2 acceptance ledger

**Native acceptance: NOT RUN. W1 remains OPEN; W2 BLOCKED.** The immutable W1.1 product base is [PR #211, e32e24014dae012ef8dbc8d5aff4f2f088ff60b9](https://github.com/dreamkinRU/drmLLMstudio/commit/e32e24014dae012ef8dbc8d5aff4f2f088ff60b9). This ledger is a scenario, not a release approval. A final run must use the exact independently reviewed integration SHA, which does not yet exist as an accepted candidate.

## Available evidence and limitations

| Check | Result | Evidence / limitation |
|---|---|---|
| Product base identification | PASS | GitHub exact commit and individual blob SHA checks; live PR #211 unchanged at observation. |
| Local full Git checkout HEAD | NOT RUN | Direct git clone failed TLS certificate validation; no TLS controls disabled. |
| Windows OS, build toolchain, WebView2 runtime version | NOT RUN | Execution host is Linux; no Windows runner or physical Windows session. |
| Native Portable build and executable/worker hashes | NOT RUN | No EXE built here; Chromium frontend bundle is not native evidence. |
| Open native Tauri window, actual WebView2 | NOT RUN | No native launch observed. |
| Apply/Restore and external import without restart/rebuild | NOT RUN | Required in native WebView2; separate Chromium fixture is only frontend evidence. |
| Preserve actual model, chat, SQLite history | NOT RUN | Browser uses simulated IPC; not a claim of native model operation or SQLite persistence. |
| Native 5 warmups + 30 visible theme changes, <=100 ms | NOT RUN | Chromium is a separate measurement. |
| Native roadmap count/filter 109 S and 54 G | NOT RUN | Check both counts in native application; source registry and Chromium are separate. |
| R1 native acceptance matrix | NOT RUN | Remains separately BLOCKED until independent proof; see [R1 plan](../../engineering/R1_NATIVE_ACCEPTANCE_PLAN.md). |

Browser-only evidence on Linux, Chromium 158.0.8127.0, using the SHA-verified Desktop source fixture plus staged D3-05/D3-06 changes:
[skin selection](https://github.com/dreamkinRU/drmLLMstudio/commit/5a7792bfebac6ac1656da63982fe782745ce8763), [restore](https://github.com/dreamkinRU/drmLLMstudio/commit/910b19c7fc6bf7c95966d076db4c6d65f2438948), [latency scenario](https://github.com/dreamkinRU/drmLLMstudio/commit/a0b9147483d731dab3fc514332707d94734c28ea), [no rebuild scenario](https://github.com/dreamkinRU/drmLLMstudio/commit/4a8912446a1d48bde4c185eb8bd86b2bfcc18005). This combined source fixture was not a native checkout. Existing desktop-browser.py PASS; 5+30 changes median 44.65 ms, nearest-rank p95 45.60 ms, max 45.70 ms, 0/30 above 100 ms. External import, invalid palette rejection, restore, simulated model/session/chat/history, no document reload or app.js reload, unchanged dist SHA256: PASS in Chromium only.

## Reproducible Windows scenario (owner-authorized disposable test)

Use Windows 10/11 x64 with supported WebView2, Visual Studio C++ Build Tools, pinned Node/Rust MSVC (see repository docs), Python, CMake and Ninja. Prefer CPU for the initial Visual test unless a Vulkan-specific test is authorized. Hardware Vulkan inference is separate. Do not publish a release or install NSIS.

1. Obtain the final independently reviewed candidate into a new checkout; verify the exact full SHA before building. Run `git rev-parse HEAD`, `git status --porcelain`, `git diff --check <base> HEAD`; retain outputs. Record `Get-ComputerInfo -Property WindowsProductName,WindowsVersion,OsBuildNumber`, `node --version`, `npm --version`, `python --version`, `rustup toolchain list`. Record the installed Microsoft Edge WebView2 Runtime version from Windows Apps or the runtime's versioned executable `(Get-Item <actual-path-to-msedgewebview2.exe>).VersionInfo.ProductVersion`; do not infer it from Edge browser version.
2. Execute from repo root in PowerShell, with build output saved to an evidence directory outside source:
   ```powershell
   .\apps\desktop\build-local.ps1 -Backend CPU 2>&1 | Tee-Object "$env:TEMP\w11-native-build.log"
   ```
   Require script exit success, actual Portable payload, both EXEs and their SHA256SUMS verification. The existing script uses locked dependencies/worker and pinned Rust 1.100.1, and packages Portable. Extract into a fresh user-writable test folder, verify hashes using `Get-FileHash -Algorithm SHA256`, record SHA of EXE, worker and dist files. Start `drmLLMstudio.exe` with its worker beside it, record app and WebView2 PID, executable path, and logs. A build or --self-check alone does not establish a visible native window.
3. In a disposable session choose a real authorized local GGUF, create a chat, generate a real response, persist history, confirm model selection and draft text. Record before state (session ID, model path/hash, displayed chat and history hashes), not personal text or model contents in public logs. Verify native storage by opening the same session again. Stop if generation or storage fails.
4. In Settings → Внешний вид, choose Cyber Grid and Terminal Classic, click Apply; require expected visible colors and no loss of current state. Restore from the gallery and from Экспорт / Импорт. Check actual native resize/keyboard at 1440 width and the application's configured minimum (640); mobile 390 is the separate browser layout case. Restore must be disabled until a previous configuration exists. Save screenshots with viewport and runtime version.
5. Without rebuilding or restarting, import a new valid .drmskin with a different high-contrast accent through file input; confirm draft not active before Apply, audited Apply changes CSS, then restore. Import an invalid accent and require rejection. Compare before/after dist and executable SHA256, process PID, document identity and script loads, model/session/history/draft. Record actual observed WebView2 instrumentation, using an authorized test build or supported DevTools instrumentation (no security gate changes). If document identity or timing cannot be observed, mark NOT RUN rather than use a stopwatch or infer from only PID.
6. Measure inside the native document: capture performance.now at the actual Apply event; poll computed --accent until expected and two further rAFs are completed. Record 5 discarded warmups, then 30 alternating Cyber Grid/Terminal Classic samples, browser/runtime version, median, nearest-rank p95, max, count >100 ms and any timeout/errors. Report FAIL if any sample exceeds 100 ms; missing native instrumentation is NOT RUN. Do not treat Chromium's 30 results as native samples.
7. Settings → План разработки: assert exactly 163 rows, 109 S, 54 G, test search and status filters. Record screenshots and exact source SHA. Compare integrated candidate against main; do not merge without acceptance. Preserve logs, hashes, raw JSON and source/run identifiers outside private data; document each row PASS/FAIL/NOT RUN independently.
8. Complete the independent [R1 plan](../../engineering/R1_NATIVE_ACCEPTANCE_PLAN.md), not just Visual or local resident CPU/GPU paths. Owner must authorize release separately.

Native status after this document remains **NOT RUN** on every Windows runtime criterion.
