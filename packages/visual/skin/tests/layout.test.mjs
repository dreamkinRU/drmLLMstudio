import test from "node:test";
import assert from "node:assert/strict";
import {
  freshLayout, validateLayout, moveBlock, resizeBlock, toggleLock,
  setDensity, setEffects, applyLayoutProfile, layoutProfileIds,
  exportLayout, importLayout, findCollisions, rectsOverlap, placeBlockAt,
  moveSelection, alignSelection, distributeSelection, autoArrange, ALIGN_MODES, reorderMetric, metricOrder, METRIC_NAMES,
  LAYOUT_FORMAT, LAYOUT_MAX_BYTES
} from "../layout.mjs";

test("fresh layout is valid, unlocked and collision-free", () => {
  const layout = freshLayout();
  assert.equal(layout.locked, false);
  assert.equal(findCollisions(layout).length, 0);
  assert.deepEqual(Object.keys(layout.blocks).sort(), ["console", "hardware", "plugins", "status"]);
});

test("validateLayout rejects bad schema, out-of-grid rects and overlaps", () => {
  assert.throws(() => validateLayout(null), /Некорректная раскладка/);
  assert.throws(() => validateLayout({ ...freshLayout(), version: 2 }), /Некорректная раскладка/);
  const out = freshLayout();
  out.blocks.console.w = 99;
  assert.throws(() => validateLayout(out), /вне сетки/);
  const overlap = freshLayout();
  overlap.blocks.hardware = { x: 0, y: 0, w: 4, h: 4 };
  assert.throws(() => validateLayout(overlap), /перекрываются/);
  const missing = freshLayout();
  delete missing.blocks.status;
  assert.throws(() => validateLayout(missing), /Некорректные блоки/);
});

test("moveBlock moves on the grid and rejects collisions and out-of-bounds", () => {
  const layout = freshLayout();
  const moved = moveBlock(layout, "hardware", 0, 1);
  assert.deepEqual(moved.blocks.hardware, { x: 0, y: 7, w: 4, h: 6 });
  assert.deepEqual(layout.blocks.hardware, { x: 0, y: 6, w: 4, h: 6 });
  // pushing hardware back up into the console row collides
  assert.throws(() => moveBlock(moved, "hardware", 0, -7), /перекрываются/);
  // moving hardware right collides with status
  assert.throws(() => moveBlock(layout, "hardware", 4, 0), /перекрываются/);
  assert.throws(() => moveBlock(layout, "console", -1, 0), /границы/);
  assert.throws(() => moveBlock(layout, "console", 0, 0), /смещение/);
  assert.throws(() => moveBlock(layout, "unknown", 1, 1), /Unknown panel/);
});

test("resizeBlock respects min size, grid bounds and collisions", () => {
  const layout = freshLayout();
  const taller = resizeBlock(layout, "plugins", 4, 8);
  assert.equal(taller.blocks.plugins.h, 8);
  assert.throws(() => resizeBlock(layout, "plugins", 1, 6), /диапазона/);
  assert.throws(() => resizeBlock(layout, "console", 99, 6), /диапазона/);
  // growing status right collides with plugins
  assert.throws(() => resizeBlock(layout, "status", 8, 6), /перекрываются/);
  // growing console downward collides with the row below
  assert.throws(() => resizeBlock(layout, "console", 12, 7), /перекрываются/);
});

test("lock blocks move and resize until unlocked", () => {
  const locked = toggleLock(freshLayout());
  assert.equal(locked.locked, true);
  assert.throws(() => moveBlock(locked, "console", 1, 0), /заблокирована/);
  assert.throws(() => resizeBlock(locked, "console", 8, 8), /заблокирована/);
  const unlocked = toggleLock(locked);
  assert.equal(unlocked.locked, false);
  assert.doesNotThrow(() => moveBlock(unlocked, "plugins", 0, 1));
});

test("density and effects have exactly three modes", () => {
  const layout = freshLayout();
  assert.equal(setDensity(layout, "compact").density, "compact");
  assert.equal(setEffects(layout, "none").effects, "none");
  assert.throws(() => setDensity(layout, "huge"), /плотности/);
  assert.throws(() => setEffects(layout, "max"), /эффектов/);
});

test("layout profiles apply and are collision-free", () => {
  assert.deepEqual([...layoutProfileIds].sort(), ["compact", "focus", "standard"]);
  for (const id of layoutProfileIds) {
    const applied = applyLayoutProfile(freshLayout(), id);
    assert.equal(findCollisions(applied).length, 0);
  }
  assert.throws(() => applyLayoutProfile(freshLayout(), "nope"), /профиль/);
});

test("export/import layout round-trips and rejects foreign payloads", () => {
  const layout = moveBlock(freshLayout(), "status", 0, 1);
  const raw = exportLayout(layout);
  const payload = JSON.parse(raw);
  assert.equal(payload.format, LAYOUT_FORMAT);
  assert.equal(payload.version, 1);
  assert.deepEqual(importLayout(raw), layout);
  assert.throws(() => importLayout(JSON.stringify({ format: "drmskin", version: 1, skin: {} })), /Несовместимый формат/);
  assert.throws(() => importLayout(JSON.stringify({ format: LAYOUT_FORMAT, version: 9, layout: {} })), /Несовместимый формат/);
  assert.throws(() => importLayout("x".repeat(LAYOUT_MAX_BYTES + 1)), /слишком большой/);
  assert.throws(() => importLayout("{not json"), /JSON/);
});

test("rectsOverlap is a strict AABB test", () => {
  assert.equal(rectsOverlap({ x: 0, y: 0, w: 2, h: 2 }, { x: 1, y: 1, w: 2, h: 2 }), true);
  assert.equal(rectsOverlap({ x: 0, y: 0, w: 2, h: 2 }, { x: 2, y: 0, w: 2, h: 2 }), false);
});

test("placeBlockAt places absolutely, clamps into the grid and swaps on collision", () => {
  const layout = freshLayout();
  // free cell: plain move
  const moved = placeBlockAt(layout, "status", { x: 8, y: 20, w: 4, h: 6 });
  assert.deepEqual(moved.blocks.status, { x: 8, y: 20, w: 4, h: 6 });
  assert.equal(findCollisions(moved).length, 0);
  // occupied cell: swap rects with the occupying block
  const swapped = placeBlockAt(layout, "status", { x: 0, y: 6, w: 4, h: 6 });
  assert.deepEqual(swapped.blocks.status, { x: 0, y: 6, w: 4, h: 6 });
  assert.deepEqual(swapped.blocks.hardware, layout.blocks.status);
  assert.equal(findCollisions(swapped).length, 0);
  // out-of-grid rect is clamped, not rejected
  const clamped = placeBlockAt(layout, "status", { x: 99, y: 99, w: 6, h: 6 });
  assert.deepEqual(clamped.blocks.status, { x: 6, y: 42, w: 6, h: 6 });
  // invalid input and locked layout are rejected
  assert.throws(() => placeBlockAt(layout, "status", { x: 0, y: 0, w: 1.5, h: 2 }), /прямоугольник/);
  assert.throws(() => placeBlockAt(layout, "unknown", { x: 0, y: 0, w: 2, h: 2 }), /Unknown panel/);
  assert.throws(() => placeBlockAt(toggleLock(layout), "status", { x: 0, y: 0, w: 2, h: 2 }), /заблокирована/);
  // pseudo-blocks participate in swap too
  const withExtra = validateLayout({ ...freshLayout(), blocks: { ...freshLayout().blocks, metrics: { x: 0, y: 0, w: 12, h: 2 } } });
  const hitExtra = placeBlockAt(withExtra, "console", { x: 0, y: 0, w: 6, h: 6 });
  assert.deepEqual(hitExtra.blocks.console, { x: 0, y: 0, w: 6, h: 6 });
  assert.deepEqual(hitExtra.blocks.metrics, { x: 0, y: 0, w: 12, h: 6 });
});

test("moveSelection moves a group uniformly, clamps and rejects collisions", () => {
  const layout = freshLayout();
  const moved = moveSelection(layout, ["hardware", "status"], 0, 1);
  assert.deepEqual(moved.blocks.hardware, { x: 0, y: 7, w: 4, h: 6 });
  assert.deepEqual(moved.blocks.status, { x: 4, y: 7, w: 4, h: 6 });
  assert.equal(findCollisions(moved).length, 0);
  assert.throws(() => moveSelection(layout, ["hardware"], 0, -6), /перекрываются/);
  assert.throws(() => moveSelection(layout, [], 1, 0), /выделение/);
  assert.throws(() => moveSelection(layout, ["hardware", "hardware"], 1, 0), /Дубли/);
  assert.throws(() => moveSelection(layout, ["hardware"], 0, 0), /смещение/);
  assert.throws(() => moveSelection(toggleLock(layout), ["hardware"], 1, 0), /заблокирована/);
});

test("alignSelection aligns edges/centers and rejects bad modes", () => {
  const layout = validateLayout({
    ...freshLayout(),
    blocks: {
      console: { x: 0, y: 0, w: 12, h: 6 }, hardware: { x: 0, y: 6, w: 4, h: 6 },
      status: { x: 6, y: 6, w: 6, h: 6 }, plugins: { x: 0, y: 12, w: 4, h: 6 }
    }
  });
  assert.deepEqual(ALIGN_MODES, ["left", "centerX", "right", "top", "centerY", "bottom"]);
  const left = alignSelection(layout, ["hardware", "plugins"], "left");
  assert.equal(left.blocks.hardware.x, 0);
  assert.equal(left.blocks.plugins.x, 0);
  const right = alignSelection(layout, ["hardware", "plugins"], "right");
  assert.equal(right.blocks.hardware.x + right.blocks.hardware.w, 4);
  assert.equal(right.blocks.plugins.x + right.blocks.plugins.w, 4);
  assert.throws(() => alignSelection(layout, ["hardware"], "diagonal"), /выравнивания/);
});

test("distributeSelection spreads >=3 blocks with equal gaps", () => {
  const layout = freshLayout();
  const ids = ["hardware", "status", "plugins"];
  const dist = distributeSelection(layout, ids, "x");
  const sorted = [...ids].sort((a, b) => dist.blocks[a].x - dist.blocks[b].x);
  const gaps = [dist.blocks[sorted[1]].x - (dist.blocks[sorted[0]].x + dist.blocks[sorted[0]].w),
                dist.blocks[sorted[2]].x - (dist.blocks[sorted[1]].x + dist.blocks[sorted[1]].w)];
  assert.ok(Math.abs(gaps[0] - gaps[1]) <= 1, gaps);
  assert.equal(findCollisions(dist).length, 0);
  assert.throws(() => distributeSelection(layout, ["hardware", "status"], "x"), /минимум 3/);
  assert.throws(() => distributeSelection(layout, ids, "z"), /ось/);
});

test("reorderMetric reorders metric cards and validates metricsOrder", () => {
  const layout = freshLayout();
  assert.deepEqual(metricOrder(layout), [...METRIC_NAMES]);
  const r = reorderMetric(layout, "RAM", 0);
  assert.equal(metricOrder(r)[0], "RAM");
  assert.throws(() => reorderMetric(toggleLock(layout), "RAM", 0), /заблокирована/);
  assert.throws(() => reorderMetric(layout, "Nope", 0), /метрика/);
  const bad = { ...layout, metricsOrder: ["RAM", "RAM"] };
  assert.throws(() => validateLayout(bad), /метрик/);
  const ok = { ...layout, metricsOrder: ["LLM", "CPU"] };
  assert.deepEqual(metricOrder(ok), ["LLM", "CPU"]);
});

test("autoArrange shelf-packs without overlaps and keeps validity", () => {
  const layout = freshLayout();
  const packed = autoArrange(layout);
  assert.equal(findCollisions(packed).length, 0);
  validateLayout(packed);
  const withMetrics = validateLayout({ ...layout, blocks: { ...layout.blocks, metrics: { x: 0, y: 0, w: 12, h: 2 } } });
  const packedM = autoArrange(withMetrics);
  assert.deepEqual(packedM.blocks.metrics, { x: 0, y: 0, w: 12, h: 2 });
  assert.equal(findCollisions(packedM).length, 0);
  assert.throws(() => autoArrange(toggleLock(layout)), /заблокирована/);
});
