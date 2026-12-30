# Tauri security / IPC audit — drmLLMstudio v0.1.46 (2026-12-30)

Scope: `apps/desktop/src-tauri` (Tauri v2.8.5, `custom-protocol` feature) + frontend invoke surface.
Method: checklists from tauri-skills (`tauri-security`, `tauri-ipc`, `tauri-framework-security`).

## 1. Capability / ACL surface

- Single capability file `capabilities/diagnostics.json`, bound to window label `main` only. No `remote` domains, no `core:default` blanket grant — every permission is an explicit `allow-*` / `core:*:allow-*` entry. **PASS.**
- Allowed core permissions are minimal: window `close/minimize/toggle-maximize/start-dragging`, event `listen/unlisten`. No shell/fs/http/dialog plugin permissions are granted to the webview. **PASS.**
- `tauri.conf.json` → `app.security.csp`: `default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'`. No `'unsafe-inline'`/`'unsafe-eval'`. **PASS.**
- No `dangerousDisableAssetCspModification`, no `remoteDomainIpcAccess`, no devtools in release. `frontendDist` is the built `../dist` (no dev server in prod). **PASS.**
- `#![forbid(unsafe_code)]` in `main.rs`. **PASS.**

## 2. IPC command surface (21 commands, all registered in `main.rs`)

| Command | Risk | Validation found |
|---|---|---|
| `save_text_file` | fs write | plain-name check (`validate_export_name`, rejects path separators/`..`), 1 MiB cap, writes only under `app_config_dir/exports`. **PASS** |
| `start_model_download` / `cancel_model_download` | network + fs | `https://` only, file name rejects `/ \\ ..`, size ≤ 512 GiB, mandatory sha256 hex, target under `app_data_dir/models`, ≤ 4 concurrent jobs. **PASS** |
| `update_portable` / `check_portable_update` | process spawn | embedded `portable_update.ps1` via stdin `-EncodedCommand` (no command-line injection), fixed `SystemRoot`-relative powershell path, `CREATE_NO_WINDOW` (0x08000000), args passed via env vars. **PASS** |
| `read_*` / `list_*` / `create_session` / `configure_local_inference` / `generate_local` / `cancel_generation` / `emit_obs_event` | state read/write | routed through `drm-policy` grants; desktop caller is granted only read actions at startup (`main.rs` `Host::new`); cancel is policy-denied unless a trusted running generation is admitted. **PASS** |
| window controls | low | invoked via `plugin:window|*` bridge with fixture denial path. **PASS** |

Frontend invoke surface (`apps/desktop/src/adapters/*`) matches the registered handler list 1:1; no dynamic command names. No `dangerouslySetInnerHTML`/`innerHTML`/`eval` in the frontend. **PASS.**

## 3. Loopback monitor (`src/monitor.rs`)

- Binds `127.0.0.1` only (ephemeral port fallback), never `0.0.0.0`. **PASS.**
- Every `/api` route requires a per-launch random token (`token_eq`, constant-time compare) and Host/Origin allowlist limited to `127.0.0.1`/`localhost` (DNS-rebinding guard, G-MON-01). No CORS headers. Max concurrent connections capped. **PASS.**
- Read-state + stop/cancel routes only; shutdown on app exit. **PASS.**
- Residual risk (accepted): any local process that reads the token from the served page can query the monitor. Token is per-launch and loopback-only; documented in `docs/engineering/LOOPBACK_MONITOR_DESIGN.md`.

## 4. Findings

| # | Severity | Finding | Recommendation |
|---|---|---|---|
| A1 | low | `save_text_file` name check is deny-list style (`contains ..`) but also rejects `/` and `\\`; on Windows additional reserved chars (`:`, `*`, …) are still allowed by the OS and would simply fail at write time | add an allow-list regex `^[\w.-]+$` |
| A2 | low | `start_model_download` trusts caller-supplied `expected_sha256`; a wrong-but-well-formed hash yields a failed download, not corruption (hash is verified) | none; note in contracts docs |
| A3 | info | Loopback monitor token visible to any local process reading the page | keep loopback-only bind; consider per-request nonce if a remote surface is ever added |
| A4 | info | No tauri plugins in use; all fs/network/process access is hand-rolled std code under `src-tauri/src` | keep the zero-plugin rule; audit any future plugin addition in this file |

## 5. Verdict

No high/medium findings. The webview has no shell/fs/http/plugin capability; all 21 IPC commands validate their inputs; the only network listener is loopback + token + Host allowlist. Audit passes for v0.1.46.
