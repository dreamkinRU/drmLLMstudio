// Workspace layout engine for SkinStudio. Host-neutral: no DOM, React, Tauri,
// Rust, storage or network. Geometry lives in grid cells; block ids come from
// the shared panel registry (read-only import).
import { panelIds } from "../foundation.mjs";
import { exactKeys } from "./shared.mjs";

export const LAYOUT_FORMAT = "drmlayout";
export const LAYOUT_VERSION = 1;
export const LAYOUT_MAX_BYTES = 65536;
export const LAYOUT_MIN_COLS = 4;
export const LAYOUT_MAX_COLS = 24;
export const LAYOUT_MIN_BLOCK = 2;
export const LAYOUT_MAX_ROWS = 48;
export const DEFAULT_COLS = 12;
// Псевдо-блоки редактора рабочего пространства (сверх panelIds): метрики и блоки страницы чата.
export const EXTRA_BLOCKS = Object.freeze(["metrics", "chatMain", "chatResources"]);
export const METRIC_NAMES = Object.freeze(["Runtime", "CPU", "RAM", "GPU", "VRAM", "Таймеры", "LLM"]);
const isKnownBlock=(id)=>panelIds.includes(id)||EXTRA_BLOCKS.includes(id);
export const HISTORY_LIMIT = 50;

const densities = ["compact", "comfortable", "spacious"];
const effects = ["none", "subtle", "full"];

function validRect(r, cols) {
  return !!r && typeof r === "object" && !Array.isArray(r) &&
    exactKeys(r, ["x", "y", "w", "h"]) &&
    Number.isInteger(r.x) && Number.isInteger(r.y) &&
    Number.isInteger(r.w) && Number.isInteger(r.h) &&
    r.x >= 0 && r.y >= 0 &&
    r.w >= LAYOUT_MIN_BLOCK && r.h >= LAYOUT_MIN_BLOCK &&
    r.x + r.w <= cols && r.y + r.h <= LAYOUT_MAX_ROWS;
}

export function rectsOverlap(a, b) {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

export function findCollisions(layout, exceptId = null) {
  const ids = Object.keys(layout.blocks).filter(id => id !== exceptId);
  const pairs = [];
  for (let i = 0; i < ids.length; i++) {
    for (let j = i + 1; j < ids.length; j++) {
      if (rectsOverlap(layout.blocks[ids[i]], layout.blocks[ids[j]])) pairs.push([ids[i], ids[j]]);
    }
  }
  return pairs;
}

export function validateLayout(value) {
  if (!value || typeof value !== "object" || Array.isArray(value) ||
      !exactKeys(value, ["version", "locked", "density", "effects", "grid", "blocks", "metricsOrder"]) &&
      !exactKeys(value, ["version", "locked", "density", "effects", "grid", "blocks"]) ||
      value.version !== LAYOUT_VERSION || typeof value.locked !== "boolean" ||
      !densities.includes(value.density) || !effects.includes(value.effects)) {
    throw Error("Некорректная раскладка");
  }
  if (value.metricsOrder !== undefined &&
      (!Array.isArray(value.metricsOrder) || value.metricsOrder.some(m => typeof m !== "string") ||
       new Set(value.metricsOrder).size !== value.metricsOrder.length)) {
    throw Error("Некорректный порядок метрик");
  }
  const grid = value.grid;
  if (!grid || typeof grid !== "object" || !exactKeys(grid, ["cols"]) ||
      !Number.isInteger(grid.cols) || grid.cols < LAYOUT_MIN_COLS || grid.cols > LAYOUT_MAX_COLS) {
    throw Error("Некорректная сетка раскладки");
  }
  const blocks = value.blocks;
  if (!blocks || typeof blocks !== "object" || Array.isArray(blocks) ||
      Object.keys(blocks).filter(k=>!EXTRA_BLOCKS.includes(k)).sort().join(",") !== [...panelIds].sort().join(",")) {
    throw Error("Некорректные блоки раскладки");
  }
  for (const id of panelIds) {
    if (!validRect(blocks[id], grid.cols)) throw Error("Блок вне сетки: " + id);
  }
  const clone = JSON.parse(JSON.stringify(value));
  const core = { ...clone, blocks: Object.fromEntries(Object.entries(clone.blocks).filter(([k]) => !EXTRA_BLOCKS.includes(k))) };
  if (findCollisions(core).length > 0) throw Error("Блоки перекрываются");
  return clone;
}

export function freshLayout(order = panelIds) {
  const cols = DEFAULT_COLS;
  const ids = [...order];
  const blocks = {};
  const lead = ids[0];
  blocks[lead] = { x: 0, y: 0, w: cols, h: 6 };
  const rest = ids.slice(1);
  const w = Math.max(LAYOUT_MIN_BLOCK, Math.floor(cols / Math.max(1, rest.length)));
  rest.forEach((id, i) => { blocks[id] = { x: Math.min(cols - w, i * w), y: 6, w, h: 6 }; });
  return validateLayout({
    version: LAYOUT_VERSION, locked: false, density: "comfortable", effects: "subtle",
    grid: { cols }, blocks
  });
}

function assertUnlocked(layout) {
  if (layout.locked) throw Error("Раскладка заблокирована замком");
}

const clampInt = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

// Absolute placement with swap-on-collision: the block lands on the requested
// cell rect (clamped into the grid); if exactly the dragged block would overlap
// another block, the two swap rects. This is the single commit path used by the
// pointer-driven editor, so a drop never produces an invalid layout.
export function placeBlockAt(layout, id, rect) {
  const current = validateLayout(layout);
  assertUnlocked(current);
  if (!isKnownBlock(id)) throw Error("Unknown panel");
  if (!rect || !["x", "y", "w", "h"].every(k => Number.isInteger(rect[k]))) throw Error("Некорректный прямоугольник");
  const cols = current.grid.cols;
  const w = clampInt(rect.w, LAYOUT_MIN_BLOCK, cols);
  const h = clampInt(rect.h, LAYOUT_MIN_BLOCK, LAYOUT_MAX_ROWS);
  const target = { x: clampInt(rect.x, 0, cols - w), y: clampInt(rect.y, 0, LAYOUT_MAX_ROWS - h), w, h };
  const blocks = { ...current.blocks, [id]: target };
  const hit = Object.keys(blocks).find(o => o !== id && rectsOverlap(target, blocks[o]));
  if (hit) blocks[hit] = { ...current.blocks[id] };
  return validateLayout({ ...current, blocks });
}

function placeBlock(layout, id, rect) {
  if (!isKnownBlock(id)) throw Error("Unknown panel");
  const cols = layout.grid.cols;
  const clamped = {
    x: Math.max(0, Math.min(rect.x, cols - rect.w)),
    y: Math.max(0, Math.min(rect.y, LAYOUT_MAX_ROWS - rect.h)),
    w: rect.w, h: rect.h
  };
  if (clamped.x !== rect.x || clamped.y !== rect.y) throw Error("Блок выходит за границы сетки");
  const next = validateLayout({ ...layout, blocks: { ...layout.blocks, [id]: clamped } });
  if (findCollisions(next, id).length > 0 || findCollisions(next).length > 0) throw Error("Блоки перекрываются");
  return next;
}

export function moveBlock(layout, id, dx, dy) {
  const current = validateLayout(layout);
  assertUnlocked(current);
  if (!isKnownBlock(id)) throw Error("Unknown panel");
  if (!Number.isInteger(dx) || !Number.isInteger(dy) || (dx === 0 && dy === 0)) throw Error("Некорректное смещение");
  const r = current.blocks[id];
  return placeBlock(current, id, { x: r.x + dx, y: r.y + dy, w: r.w, h: r.h });
}

export function resizeBlock(layout, id, w, h) {
  const current = validateLayout(layout);
  assertUnlocked(current);
  if (!isKnownBlock(id)) throw Error("Unknown panel");
  if (!Number.isInteger(w) || !Number.isInteger(h)) throw Error("Некорректный размер");
  if (w < LAYOUT_MIN_BLOCK || h < LAYOUT_MIN_BLOCK || w > current.grid.cols || h > LAYOUT_MAX_ROWS) {
    throw Error("Размер вне допустимого диапазона");
  }
  const r = current.blocks[id];
  return placeBlock(current, id, { x: r.x, y: r.y, w, h });
}

export function metricOrder(layout) {
  const current = validateLayout(layout);
  const order = current.metricsOrder ?? METRIC_NAMES;
  return order.filter(m => METRIC_NAMES.includes(m));
}

export function reorderMetric(layout, name, toIndex) {
  const current = validateLayout(layout);
  assertUnlocked(current);
  if (!METRIC_NAMES.includes(name)) throw Error("Неизвестная метрика");
  const order = metricOrder(current).filter(m => m !== name);
  const idx = Math.max(0, Math.min(toIndex, order.length));
  order.splice(idx, 0, name);
  return { ...current, metricsOrder: order };
}

export function toggleLock(layout) {
  const current = validateLayout(layout);
  return { ...current, locked: !current.locked };
}

// --- Multi-block editor operations (Pro editor v1) ---
// All ops treat every block (including EXTRA_BLOCKS) as collidable, move the
// whole selection uniformly and never produce an invalid layout.

function collidesWithAny(rect, blocks, exclude) {
  return Object.keys(blocks).some(id => !exclude.has(id) && rectsOverlap(rect, blocks[id]));
}

function checkSelection(current, ids) {
  if (!Array.isArray(ids) || ids.length === 0) throw Error("Пустое выделение");
  const sel = new Set(ids);
  if (sel.size !== ids.length) throw Error("Дубли в выделении");
  for (const id of ids) if (!isKnownBlock(id)) throw Error("Unknown panel");
  return sel;
}

export function moveSelection(layout, ids, dx, dy) {
  const current = validateLayout(layout);
  assertUnlocked(current);
  const sel = checkSelection(current, ids);
  if (!Number.isInteger(dx) || !Number.isInteger(dy) || (dx === 0 && dy === 0)) throw Error("Некорректное смещение");
  const cols = current.grid.cols;
  const blocks = { ...current.blocks };
  for (const id of ids) {
    const r = current.blocks[id];
    blocks[id] = { x: clampInt(r.x + dx, 0, cols - r.w), y: clampInt(r.y + dy, 0, LAYOUT_MAX_ROWS - r.h), w: r.w, h: r.h };
  }
  for (const id of ids) {
    if (collidesWithAny(blocks[id], blocks, sel)) throw Error("Блоки перекрываются");
  }
  return validateLayout({ ...current, blocks });
}

export const ALIGN_MODES = Object.freeze(["left", "centerX", "right", "top", "centerY", "bottom"]);

export function alignSelection(layout, ids, mode) {
  const current = validateLayout(layout);
  assertUnlocked(current);
  const sel = checkSelection(current, ids);
  if (!ALIGN_MODES.includes(mode)) throw Error("Неизвестный режим выравнивания");
  const cols = current.grid.cols;
  const rects = ids.map(id => current.blocks[id]);
  let target;
  if (mode === "left") target = Math.min(...rects.map(r => r.x));
  else if (mode === "right") target = Math.max(...rects.map(r => r.x + r.w));
  else if (mode === "centerX") target = Math.round(rects.reduce((s, r) => s + r.x + r.w / 2, 0) / rects.length);
  else if (mode === "top") target = Math.min(...rects.map(r => r.y));
  else if (mode === "bottom") target = Math.max(...rects.map(r => r.y + r.h));
  else target = Math.round(rects.reduce((s, r) => s + r.y + r.h / 2, 0) / rects.length);
  const blocks = { ...current.blocks };
  for (const id of ids) {
    const r = current.blocks[id];
    if (mode.endsWith("X") || mode === "left" || mode === "right") {
      const x = mode === "right" ? target - r.w : mode === "centerX" ? Math.round(target - r.w / 2) : target;
      blocks[id] = { ...r, x: clampInt(x, 0, cols - r.w) };
    } else {
      const y = mode === "bottom" ? target - r.h : mode === "centerY" ? Math.round(target - r.h / 2) : target;
      blocks[id] = { ...r, y: clampInt(y, 0, LAYOUT_MAX_ROWS - r.h) };
    }
  }
  for (const id of ids) {
    if (collidesWithAny(blocks[id], blocks, sel)) throw Error("Блоки перекрываются");
  }
  return validateLayout({ ...current, blocks });
}

export function distributeSelection(layout, ids, axis) {
  const current = validateLayout(layout);
  assertUnlocked(current);
  const sel = checkSelection(current, ids);
  if (ids.length < 3) throw Error("Нужно минимум 3 блока");
  if (axis !== "x" && axis !== "y") throw Error("Неизвестная ось");
  const sorted = [...ids].sort((a, b) => current.blocks[a][axis] - current.blocks[b][axis]);
  const first = current.blocks[sorted[0]], last = current.blocks[sorted[sorted.length - 1]];
  const span = (axis === "x" ? last.x + last.w : last.y + last.h) - first[axis];
  const total = sorted.reduce((s, id) => s + current.blocks[id][axis === "x" ? "w" : "h"], 0);
  const gap = (span - total) / (sorted.length - 1);
  if (gap < 0) throw Error("Блоки перекрываются при распределении");
  const blocks = { ...current.blocks };
  let cursor = first[axis];
  for (const id of sorted) {
    const r = current.blocks[id];
    const size = axis === "x" ? r.w : r.h;
    const v = axis === "x" ? { ...r, x: Math.round(cursor) } : { ...r, y: Math.round(cursor) };
    blocks[id] = axis === "x" ? { ...v, x: clampInt(v.x, 0, current.grid.cols - r.w) } : { ...v, y: clampInt(v.y, 0, LAYOUT_MAX_ROWS - r.h) };
    cursor += size + gap;
  }
  for (const id of ids) {
    if (collidesWithAny(blocks[id], blocks, sel)) throw Error("Блоки перекрываются");
  }
  return validateLayout({ ...current, blocks });
}

// Shelf-pack all blocks into the grid without overlaps; metrics (if present)
// keeps the full-width lead row.
export function autoArrange(layout) {
  const current = validateLayout(layout);
  assertUnlocked(current);
  const cols = current.grid.cols;
  const ids = Object.keys(current.blocks).sort((a, b) =>
    (b === "metrics" ? 1 : 0) - (a === "metrics" ? 1 : 0) ||
    current.blocks[a].y - current.blocks[b].y || current.blocks[a].x - current.blocks[b].x);
  const blocks = {};
  let cursorX = 0, cursorY = 0, rowH = 0;
  for (const id of ids) {
    const r = current.blocks[id];
    const w = Math.min(r.w, cols);
    const h = Math.max(LAYOUT_MIN_BLOCK, Math.min(r.h, LAYOUT_MAX_ROWS));
    if (cursorX + w > cols) { cursorX = 0; cursorY += rowH; rowH = 0; }
    if (cursorY + h > LAYOUT_MAX_ROWS) throw Error("Не влезает в сетку: " + id);
    blocks[id] = { x: cursorX, y: cursorY, w, h };
    cursorX += w;
    rowH = Math.max(rowH, h);
  }
  return validateLayout({ ...current, blocks });
}

export function setDensity(layout, density) {
  const current = validateLayout(layout);
  if (!densities.includes(density)) throw Error("Неизвестный режим плотности");
  return { ...current, density };
}

export function setEffects(layout, effectsLevel) {
  const current = validateLayout(layout);
  if (!effects.includes(effectsLevel)) throw Error("Неизвестный режим эффектов");
  return { ...current, effects: effectsLevel };
}

const layoutProfiles = {
  standard: () => freshLayout(),
  compact: () => validateLayout({
    version: LAYOUT_VERSION, locked: false, density: "compact", effects: "none",
    grid: { cols: DEFAULT_COLS },
    blocks: {
      console: { x: 0, y: 0, w: 6, h: 6 }, hardware: { x: 6, y: 0, w: 6, h: 6 },
      status: { x: 0, y: 6, w: 6, h: 6 }, plugins: { x: 6, y: 6, w: 6, h: 6 }
    }
  }),
  focus: () => validateLayout({
    version: LAYOUT_VERSION, locked: false, density: "spacious", effects: "subtle",
    grid: { cols: DEFAULT_COLS },
    blocks: {
      console: { x: 0, y: 0, w: 12, h: 12 }, hardware: { x: 0, y: 12, w: 4, h: 4 },
      status: { x: 4, y: 12, w: 4, h: 4 }, plugins: { x: 8, y: 12, w: 4, h: 4 }
    }
  })
};

export const layoutProfileIds = Object.freeze(Object.keys(layoutProfiles));

export function applyLayoutProfile(layout, id) {
  validateLayout(layout);
  if (!Object.hasOwn(layoutProfiles, id)) throw Error("Неизвестный профиль раскладки");
  return layoutProfiles[id]();
}

export function exportLayout(layout) {
  const current = validateLayout(layout);
  return JSON.stringify({ format: LAYOUT_FORMAT, version: LAYOUT_VERSION, layout: current }, null, 2);
}

export function importLayout(raw) {
  if (typeof raw !== "string" || raw.length === 0 || raw.length > LAYOUT_MAX_BYTES) throw Error("Файл слишком большой");
  let payload;
  try { payload = JSON.parse(raw); } catch { throw Error("Некорректный JSON раскладки"); }
  if (!payload || payload.format !== LAYOUT_FORMAT || payload.version !== LAYOUT_VERSION ||
      !exactKeys(payload, ["format", "version", "layout"])) throw Error("Несовместимый формат раскладки");
  return validateLayout(payload.layout);
}
