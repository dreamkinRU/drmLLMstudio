import type { PanelId } from "../runtime.mjs";

export interface LayoutRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type LayoutDensity = "compact" | "comfortable" | "spacious";
export type LayoutEffects = "none" | "subtle" | "full";

export interface LayoutGrid {
  cols: number;
}

export interface LayoutState {
  version: 1;
  locked: boolean;
  density: LayoutDensity;
  effects: LayoutEffects;
  grid: LayoutGrid;
  blocks: Record<PanelId, LayoutRect>;
}

export const LAYOUT_FORMAT: string;
export const LAYOUT_VERSION: number;
export const LAYOUT_MAX_BYTES: number;
export const LAYOUT_MIN_COLS: number;
export const LAYOUT_MAX_COLS: number;
export const LAYOUT_MIN_BLOCK: number;
export const LAYOUT_MAX_ROWS: number;
export const DEFAULT_COLS: number;
export const HISTORY_LIMIT: number;
export const layoutProfileIds: readonly string[];

export function validateLayout(value: unknown): LayoutState;
export function freshLayout(order?: readonly PanelId[]): LayoutState;
export function rectsOverlap(a: LayoutRect, b: LayoutRect): boolean;
export function findCollisions(layout: LayoutState, exceptId?: PanelId | null): [PanelId, PanelId][];
export function moveBlock(layout: LayoutState, id: PanelId, dx: number, dy: number): LayoutState;
export function resizeBlock(layout: LayoutState, id: PanelId, w: number, h: number): LayoutState;
export function placeBlockAt(layout: LayoutState, id: PanelId, rect: LayoutRect): LayoutState;
export function moveSelection(layout: LayoutState, ids: readonly PanelId[], dx: number, dy: number): LayoutState;
export const ALIGN_MODES: readonly string[];
export function alignSelection(layout: LayoutState, ids: readonly PanelId[], mode: string): LayoutState;
export function distributeSelection(layout: LayoutState, ids: readonly PanelId[], axis: "x" | "y"): LayoutState;
export function autoArrange(layout: LayoutState): LayoutState;
export const METRIC_NAMES: readonly string[];
export function metricOrder(layout: LayoutState): string[];
export function reorderMetric(layout: LayoutState, name: string, toIndex: number): LayoutState;
export function toggleLock(layout: LayoutState): LayoutState;
export function setDensity(layout: LayoutState, density: LayoutDensity): LayoutState;
export function setEffects(layout: LayoutState, effects: LayoutEffects): LayoutState;
export function applyLayoutProfile(layout: LayoutState, id: string): LayoutState;
export function exportLayout(layout: LayoutState): string;
export function importLayout(raw: string): LayoutState;
