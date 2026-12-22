import type { Config, Finding } from "../runtime.mjs";

export interface SkinSessionSnapshot {
  active: Config;
  draft: Config;
  canRestore: boolean;
}

export interface SkinSessionApplyResult {
  applied: boolean;
  findings: Finding[];
}

export interface SkinSession {
  current(): SkinSessionSnapshot;
  edit(transform: (draft: Config) => Config): Config;
  preview(): Config;
  cancel(): Config;
  resetDraft(): Config;
  importDraft(raw: string): Config;
  exportDraft(kind?: "skin" | "workspace" | "all"): string;
  apply(host?: Config): SkinSessionApplyResult;
  restore(host?: Config): boolean;
  rebase(host: Config): Config;
}

export function createSkinSession(initial?: Config): SkinSession;
