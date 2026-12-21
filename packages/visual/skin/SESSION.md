# drmSkin draft transaction

The `skin/session.mjs` state machine is a small, host-neutral runtime building block. It has no React, Tauri, Rust, DOM, WebGPU, or network dependencies. `createSkinSession()` isolates edits from the active skin, supports import/export of declarative `.drmskin`, blocks invalid schema or critical contrast during `apply()`, and keeps a last-known-good state for `restore()`.

This component **does not implement** the complete Skin Studio editor or replace the existing Desktop Settings screen. Its purpose is to let new editor components work against an isolated draft without adding overhead to ordinary app use. It should be integrated into Desktop Visual only after the #235 ownership boundary is stable; until then the native application retains its existing Settings implementation.

Run: `node --test packages/visual/tests/skin-session.test.mjs`.
