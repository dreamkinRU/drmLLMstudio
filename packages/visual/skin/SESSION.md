# drmSkin draft transaction

The `skin/session.mjs` state machine is a small, host-neutral runtime building block. It has no React, Tauri, Rust, DOM, WebGPU, or network dependencies. `createSkinSession()` isolates edits from the active skin, supports import/export of declarative `.drmskin`, blocks invalid schema or critical contrast during `apply()`, and keeps a last-known-good state for `restore()`.

This component **does not implement** the complete Skin Studio editor or replace the existing Desktop Settings screen. Its purpose is to let new editor components work against an isolated draft without adding overhead to ordinary app use. It should be integrated into Desktop Visual only after the #235 ownership boundary is stable; until then the native application retains its existing Settings implementation.

Run: `node --test packages/visual/tests/skin-session.test.mjs`.

## Named versions and persistence port

`createSkinSession(initial, options)` accepts an optional `options` bag:

- `options.storage` — a host-provided `SkinStorage` port (`load`/`save`/`clear`).
  The session persists the active config and named versions as versioned JSON
  (`format: "drmskinstudio"`, `version: 1`) after Apply, Restore, Rebase, and
  version changes. Stored state is untrusted input: schema or audit failures
  discard it wholesale and the session starts from `initial`. Load failures are
  treated as "no saved state"; save failures are best-effort. The session never
  imports DOM or Node storage APIs — browser hosts pass
  `createBrowserStorage()` from `browser-storage.mjs` (localStorage with an
  in-memory fallback); native hosts pass their own implementation.
- `options.versionLimit` — bounded named-version history (default 12, max 50;
  oldest entries drop first).

Versions: `saveVersion(name)` validates and audits the current draft before
storing it (blocking findings reject the save); `loadVersion(name)` loads a
version into the **draft only** — Apply keeps the audit gate; `deleteVersion(name)`
removes it. Version names are unique, trimmed, 1–80 characters. Drafts themselves
are never persisted.
