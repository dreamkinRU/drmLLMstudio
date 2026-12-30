# C4 diagrams — drmLLMstudio

One level per diagram (per `adrs-and-c4` guidance). Rendering fetches the C4-PlantUML
library from GitHub; keep the `!include` lines. Diagrams describe what exists at v0.1.46.

- [Context](context.puml) — product/business audience: user, local LLM runtime, update source.
- [Containers](container.puml) — operations/tech leads: desktop app, loopback monitor, on-disk state.
- [Components of the desktop app](component-desktop.puml) — developers of the Tauri container.
