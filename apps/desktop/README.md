# drmLLMstudio — Portable desktop

Current candidate version: **0.1.20** (`src-tauri/tauri.conf.json` is the release version source). The npm package version 0.0.0 is an internal placeholder, not the application version. There is no NSIS installer. The updater uses individual files and a SHA-256 manifest; `drmSkinStudio.zip` is a separate optional standalone download and is not part of Portable or modular update inventory.

Windows 10/11, Tauri 2 and a resident local GGUF worker. This Draft candidate requires the new Windows build and product acceptance; earlier installer results are historical; this revision ships Portable only. The local worker is distinct from the protected staged runtime. See the [runtime design and acceptance limits](../../docs/engineering/PRODUCT_RESIDENT_V010.md).

## Historical diagnostic-shell baseline

Windows-only candidate, not an installer or first chat release. React/TypeScript and Tauri 2; read-only status and hardware queries go through actual Rust Core policy using a fixed host identity. No arbitrary IPC command, file access, shell, network plugin, storage mutation or inference. No background polling. Physical GPU workload and WebView visual acceptance not claimed. Requires installed WebView2 runtime. Unsigned engineering artifact; verify SHA256 against the matching CI output before running.
 
CI builds a downloadable Windows executable with embedded frontend, tests the actual core path and runs --self-check. The self-check does not open or validate a WebView window. Source build (PowerShell from apps/desktop, after matching lock files are available):
```powershell
npm ci
npm run build
python scripts/make_icon.py
cd src-tauri
cargo +1.100.1 build --release --locked
.\target\release\drmLLMstudio.exe
```
Historical baseline used internal 0.0.0 as a build placeholder. Desktop dependency versions and separate workspace are compatibility candidates, preserving the existing Rust 1.85 Core lock. Final Visual component integration and actual AppContainer/model execution remain open. No modification to packages/visual. 

## CI optimization
Windows-only testing by owner direction; previous Linux evidence remains valid for its revision, no new Linux checks. Pull requests and main pushes only, not duplicate feature branch pushes. Cached Rust toolchains, registry sources/downloads, npm cache and separate build targets by toolchain, runner image and lock inputs; caches are disposable, no secrets or persistent self-hosted runner. First cache fill and new dependency versions still require transfers. Candidate desktop lock regenerated after observed incompatible Tauri runtime/Wry dependency resolution; exact release family based on upstream tauri-v2.8.5 manifests. Full final lock and native build verification still required.

The corrected 476-package desktop Cargo.lock and npm lock are captured from actual hosted builds. [Windows test job](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48217279266/job/148008233125): 2 native integration tests passed with the aligned Tauri family, executable build was cancelled by superseding CI changes. Final executable/artifact still requires verification. Cargo dependencies are fetched and saved before compiling, so a later compile error does not discard downloaded libraries. Target caches are per workspace and runner image (skipped if image identity unavailable), not per commit. GitHub-hosted cache restores still transfer compressed data, and eviction/runner updates require cold builds. No self-hosted runner configured.

## Build a Windows Portable package locally

From PowerShell at the repository root (or invoke the script by its path):

```powershell
# CPU worker (no Vulkan SDK required)
.\apps\desktop\build-local.ps1 -Backend CPU

# Vulkan-enabled worker (requires Vulkan SDK and LLVM/libclang)
$env:VULKAN_SDK = "C:\VulkanSDK\1.4.363.1"
$env:LIBCLANG_PATH = "C:\Program Files\LLVM\bin"
.\apps\desktop\build-local.ps1 -Backend Vulkan
```

The script builds the native GGUF worker, copies it to Tauri's target-triple external-binary path, installs the locked npm dependencies, builds the frontend and native Portable executable, then packages the application and worker as one ZIP with SHA-256 manifest to `apps/desktop/dist-local/`. It requires Windows x64, Visual Studio C++ Build Tools with the Windows SDK, Node version pinned in `.github/ci/environment.json`, Python, Rust 1.100.1 MSVC, CMake and Ninja. Vulkan mode additionally requires the pinned Vulkan SDK and LLVM/libclang. A successful Vulkan build proves backend compilation, not execution on a physical GPU.


## Product First resident runtime

The default workspace is Chat, with local GGUF settings and worker-observed runtime telemetry. The engineering control center remains available from Overview. Auto prioritizes available Vulkan memory and attempts lower placements if model load fails; explicit Vulkan does not silently select CPU. The model stays loaded across successful turns with unchanged settings, while Stop, errors, model/settings changes and exit reap the resident process. A new per-turn context is built from owned completed SQLite history. No protected AppContainer acceptance or physical GPU PASS is implied.

Portable candidate: extract the entire diagnostic build archive and keep `drmLLMstudio.exe` and `drm-stdio-local-worker.exe` in the same folder. Windows WebView2 is required. Verify both SHA-256 hashes. Portable files are distributed individually after acceptance; a ZIP is optional for first installation. No NSIS installer is built. Product acceptance on the owner's physical GPU remains outstanding.

## Обновление Portable одной кнопкой

Поместите все четыре файла Portable в доступный для записи каталог. В верхней панели нажмите «Обновить приложение» (также Ctrl+K). Обновление доступно без генерации. Кнопка получает метаданные стабильного Release и небольшой SHA256SUMS.txt, сравнивает хеши, загружает только изменённые EXE/README, а неизменённые файлы использует локально. Полный состав проверяется до закрытия приложения; встроенный PowerShell 5.1 заменяет только изменённые файлы, выполняет --self-check и перезапускает приложение. При ошибке откатывает заменённые файлы. История в %APPDATA%/drmLLMstudio и GGUF не затрагиваются.

Modular Preview сохраняет свой канал: при наличии embedded tag `preview-modular-*` или полного modular runtime automatic update выбирает только `preview-modular-*`. Если подходящий modular Release не опубликован, updater возвращает `noRelease` и не переключается на Stable, поэтому DLL и `drm-shaders.pack` не удаляются. Неполный runtime при модульном installed tag останавливает обновление до восстановления целостности. Ручной выбор полного modular Preview остаётся доступен для восстановления; файлы разных release channel нельзя смешивать без проверки полного manifest.

Публикация будущей принятой версии: тег `vX.Y.Z` должен соответствовать увеличенной версии из `src-tauri/tauri.conf.json`. GitHub Release должен быть стабильным (не Draft/prerelease), с файлами `drmLLMstudio.exe`, `drm-stdio-local-worker.exe`, `README.md`, `SHA256SUMS.txt` (три хеша). В Stable и modular Preview отдельно могут публиковаться optional `drmSkinStudio.zip` и `drmSkinStudio.zip.sha256`; они не входят в Portable/modular updater manifest и updater их игнорирует. Modular Preview содержит 11 updater-файлов плюс эти два отдельных Skin assets. Actions artifact сам по себе не является Release. Публикация остаётся отдельным решением владельца. SHA-256 выявляет повреждение пакета, но не заменяет независимую цифровую подпись или R1 TRUST-01; обновление относится к локальному Product First кандидату, не protected release.

Если GitHub Release нет или файлы не прошли проверку, приложение остаётся открытым. При аварийном выключении ПК во время замены не удаляйте каталог `.drm-portable-update`: сохраните его резервные копии перед ручным восстановлением. Текущий helper восстанавливает обработанные ошибки, но не гарантирует транзакцию при отключении питания.

### Portable 0.1.2 — chat product candidate

The owner confirmed a real Qwen3.6-35B-A3B reply from Portable 0.1.1 at `c25a060a`. This candidate retains the same native resident model/template/storage path. Empty leading `<think></think>` blocks are hidden in the chat and saved reply presentation; non-empty reasoning is separately expandable. Raw output in SQLite and inference context is unchanged. The terminal state, not the last decoder phase, controls the displayed status. Stop stays pending until the owned terminal or explicit terminal cancellation acknowledgement. Late/duplicate stream events cannot update another generation. The selected session is restored only if native storage confirms ownership; dialogue history follows the existing ascending cursor order, retains loaded pages, and reconciles the final reply with the stored record. Final native decode throughput uses the actual generated token count and elapsed time minus prefill. Device VRAM is the last device-wide snapshot, not per-process memory; requested GPU layers are not measured placement. The hosted CPU test does not establish Vulkan execution on physical RX 7800 XT. No NSIS or release publication.

### Portable 0.1.3 — always-visible console and runtime status

The workspace scrolls independently of the docked console toggle and the single-line status bar. Expand the console above the toggle; its bounded log scrolls independently. The status bar shows version, Core and generation phase, observed backend, decode token rate, output token count, device-wide VRAM snapshot, system RAM snapshot, configured context, manual-update policy and theme. Narrow windows can scroll the status bar horizontally; labels have explanatory tooltips. Missing metrics are not fabricated. The generation worker and model placement strategy are unchanged.

### Portable 0.1.4 — reasoning-only completions and token budget

The local resident worker emits its actual finish reason and output limit in the terminal metrics; a token-limit terminal no longer appears as an unqualified complete answer. A saved reasoning-only reply continues to show that no final answer was produced, even after reloading history. Copying reasoning is labeled separately. Existing SQLite records remain unchanged; the exact finish reason is a current-turn runtime metric, not persisted in historical records. The limit includes both reasoning and final-answer tokens. 2048 and 4096 are selectable only when less than the chosen context. Default stays 512; lowering context keeps the selected budget valid. The local-only per-turn absolute time bound scales in five-minute increments per 512 requested tokens (5–40 minutes), with five-minute no-delta and model-loading bounds and existing Stop/reap behavior. Longer limits are opt-in, not an automatic retry or a guarantee of an answer. For slow or VRAM-constrained models, use a fresh session and a concise prompt or smaller GGUF. No template or sampler changes.


### Portable 0.1.5 — fast reply and Vulkan load diagnostics

The response mode is available next to Send. Model default is unchanged for the prompt; Fast is a per-turn opt-in for GGUF Qwen3-family models whose metadata and rendered assistant suffix support a closed reasoning block. The worker reports the applied policy or unsupported fallback; no promise that an individual model obeys it. Changing only this mode keeps the resident model loaded. For reasoning-only current completions, Prepare fast retry fills the original prompt and selects Fast, without sending automatically. Saved SQLite transcripts remain unchanged; inference context contains final assistant text only, and reasoning-only records are omitted. An implicit opening think tag from a compatible rendered template is represented in the streamed transcript without counting it as a generated token. The protected path is unchanged.

Runtime now distinguishes the requested GPU placement from the native loader's reported offload count and the reported model buffers allocated on GPU and host. Missing loader data stays unknown; counts may include an output layer and are not GPU utilization measurements. Additional 40/48/56/60 layer presets allow a narrower controlled comparison near VRAM saturation. The default Auto strategy, context, sampler and backend remain unchanged. Actual Qwen3.8 compatibility, final answer, placement and throughput on RX 7800 XT require owner-device verification.
