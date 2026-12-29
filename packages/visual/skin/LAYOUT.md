# Workspace layout schema (SkinStudio, WP A2)

Editor-specific companion of the shared `Config` (which stays Lead-owned and
unchanged). Pure model in `layout.mjs`; transactional draft + undo/redo +
persistence live in `session.mjs` (`editLayout`/`undoLayout`/`redoLayout`,
`exportLayoutDraft`/`importLayoutDraft`).

## Schema — `drmlayout` v1

```json
{
  "format": "drmlayout",
  "version": 1,
  "layout": {
    "version": 1,
    "locked": false,
    "density": "compact | comfortable | spacious",
    "effects": "none | subtle | full",
    "grid": { "cols": 12 },
    "blocks": { "console": { "x": 0, "y": 0, "w": 12, "h": 6 }, "...": {} }
  }
}
```

- Block ids are the shared `PanelId` values (`console`, `hardware`, `status`, `plugins`); every id must be present exactly once.
- Geometry is in grid cells: `x,y` top-left, `w,h` size. `0 ≤ x`, `0 ≤ y`, `w,h ≥ 2`, `x+w ≤ cols`, `y+h ≤ 48`, `4 ≤ cols ≤ 24`.
- A layout is valid only when no two blocks overlap (strict AABB).
- `locked` (the замок) rejects `moveBlock`/`resizeBlock` until unlocked.
- Three density modes and three effect modes per owner decision (#506).

## Operations

- `moveBlock(layout, id, dx, dy)` / `resizeBlock(layout, id, w, h)` — grid-snapped, bounds-checked, collision-rejecting; throw on locked/invalid.
- `toggleLock`, `setDensity`, `setEffects`, `applyLayoutProfile` (`standard`/`compact`/`focus`).
- `exportLayout` / `importLayout` — `.drmlayout` JSON, ≤ 64 КБ, format+version checked; `.drmskin` import/export in the session is untouched (compatibility).

## Persistence and compatibility

The session storage envelope (`drmskinstudio` v1) gains an optional `layout`
field with the active layout. Old payloads without it read as the default
layout; old readers ignore the unknown field. Stored layouts that fail
validation fall back to the default without discarding saved skins/versions.

Run: `node --test packages/visual/skin/tests/layout.test.mjs packages/visual/skin/tests/session-layout.test.mjs`
