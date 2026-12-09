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
