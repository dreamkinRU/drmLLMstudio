# drmSkin Studio standalone
From apps/desktop run npm ci, then npm run skin:build.
Serve dist-skin with a static HTTP server (for example python -m http.server 8080 --directory dist-skin).
Open http://localhost:8080. No Tauri, Rust, Core or model required.
The existing editor is mounted directly; Apply updates the host's in-memory active config.
Import/export use the existing editor. Active theme and named versions persist via browser storage; drafts are not persisted.
The existing locked desktop frontend dependencies are reused; no new dependencies.
