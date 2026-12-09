# drmLLMstudio — first desktop diagnostic shell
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
No app version selected; internal 0.0.0 is a build placeholder. Desktop dependency versions and separate workspace are compatibility candidates, preserving the existing Rust 1.85 Core lock. Final Visual component integration and actual AppContainer/model execution remain open. No modification to packages/visual. 

## CI optimization
Windows-only testing by owner direction; previous Linux evidence remains valid for its revision, no new Linux checks. Pull requests and main pushes only, not duplicate feature branch pushes. Cached Rust toolchains, registry sources/downloads, npm cache and separate build targets by toolchain, runner image and lock inputs; caches are disposable, no secrets or persistent self-hosted runner. First cache fill and new dependency versions still require transfers. Candidate desktop lock regenerated after observed incompatible Tauri runtime/Wry dependency resolution; exact release family based on upstream tauri-v2.8.5 manifests. Full final lock and native build verification still required.

The corrected 476-package desktop Cargo.lock and npm lock are captured from actual hosted builds. [Windows test job](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48217279266/job/148008233125): 2 native integration tests passed with the aligned Tauri family, executable build was cancelled by superseding CI changes. Final executable/artifact still requires verification. Cargo dependencies are fetched and saved before compiling, so a later compile error does not discard downloaded libraries. Target caches are per workspace and runner image (skipped if image identity unavailable), not per commit. GitHub-hosted cache restores still transfer compressed data, and eviction/runner updates require cold builds. No self-hosted runner configured.
