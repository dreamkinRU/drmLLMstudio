import type { Config, Finding, Palette } from "./runtime.mjs";
import type { SkinProfile } from "./skin/profiles.mjs";

export const registry: readonly { id: string; tier: string; severity: Finding["severity"]; fix: string }[];
export function runRules(config: Config, rects?: { id: string; width: number; scrollWidth: number }[]): Finding[];
export type ContrastFix = {
  foreground: Exclude<keyof Palette, "bg" | "panel">;
  background: "bg" | "panel";
  ratio: number;
  color: string;
  suggestedRatio: number;
  note: string;
};
export type PresetAudit = {
  id: string;
  name: string;
  findings: Finding[];
  minimum: { foreground: Exclude<keyof Palette, "bg" | "panel">; background: "bg" | "panel"; ratio: number };
  fixes: ContrastFix[];
  status: "PASS" | "FAIL";
};
export function runPresetRules(presets?: readonly SkinProfile[]): PresetAudit[];
export function contrastFixesFor(config: Config): ContrastFix[];
export function validateRegistry(r?: unknown): boolean;
export const severities: readonly Finding["severity"][];
export function filterBySeverity<T extends { severity: Finding["severity"] }>(items: readonly T[], severity?: "ALL" | Finding["severity"]): T[];
