# ADR 0001 — Block edit mode на чистом layout-движке

## Status

Accepted (2026-12-30, v0.1.47). Supersedes the ad-hoc drag logic in `StudioApp.tsx`.

## Context

Режим редактирования раскладки (замок 🔒) должен работать одинаково в студии и в
standalone-демо `docs/block-editor-demo.html`. Раньше drag-логика жила в UI: per-slot
pointer handlers, ручной swap в catch, clamp-логика дублировалась — из-за чего демо
(другой ROW_PX в CSS) и студия расходились, а swap мог вернуть невалидную раскладку.

## Decision

Вся геометрия и commit семантика живут в host-neutral движке `packages/visual/skin/layout.mjs`:
`placeBlockAt(layout, id, rect)` — absolute placement с clamp в сетку и swap при коллизии
с ровно одним блоком; результат всегда проходит `validateLayout`. UI (Studio и демо)
только ведёт pointer-drag через window-level listeners и коммитит через `placeBlockAt`.
`moveBlock`/`resizeBlock` остаются строгими (бросают на коллизии) для программного API.

## Consequences

- Плюс: один источник правды, демо и студия не расходятся; drop никогда не даёт невалидную
  раскладку; движок покрыт node-тестами (`packages/visual/skin/tests/layout.test.mjs`).
- Минус: UI зависит от window-level pointer listeners — нужно следить, чтобы drag не
  начинался по interactive-элементам (button/input/select/textarea/a).
