# Portable 0.1.7 — candidate inventory

PR #193. Version authority: `apps/desktop/src-tauri/tauri.conf.json`. Do not bump until acceptance. Distribution is Portable only; retain the technical in-app updater ZIP, no NSIS or additional distribution archive.

- GGUF metadata: `crates/drm-llm/src/gguf.rs`.
- Chat projection and continuation: `apps/desktop/src/chatPresentation.ts`.
- UI and renderer: `apps/desktop/src/main.tsx`.
- Build cache evidence: `docs/BUILD_CACHE_KNOWLEDGE.md`.

Baseline aa45fea7: Fast 50615757851 and Production 50615757845 passed. New changes require fresh CI. Hybrid recurrent memory remains unknown; do not auto-apply a conventional KV estimate to hybrid models. Physical Vulkan acceptance is separate from CI.
