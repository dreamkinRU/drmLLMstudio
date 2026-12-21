# Standalone browser Visual fixture

Run `cd apps/desktop && npm ci && npm run build:browser-fixture`. Serve
`dist/browser-fixture/` from any static local server and open `index.html`.
No paid APIs, backend service, or Tauri runtime is needed to render Visual.

The visible **BROWSER FIXTURE** label is intentional. Core status, hardware,
dialogue entries and session names are synthetic. Session discovery may show
`fixture-session` with 45 synthetic records. GGUF generation, model selection,
native Stop, updater and file export are **not implemented in the browser fixture**.
The standalone preview is an independent development/visual inspection mode,
not an assertion that the full desktop LLM product works in a browser.

Real Desktop injects original native services through `src/main.tsx`.
This change adds no process, server, IPC call or polling mechanism.
