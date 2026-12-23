import type { Config, Finding } from "../runtime.mjs";

export interface SkinSessionSnapshot {
  active: Config;
  draft: Config;
  canRestore: boolean;
  versions: SkinVersionMeta[];
}

export interface SkinSessionApplyResult {
  applied: boolean;
  findings: Finding[];
}

/** Host-provided persistence port. The session never imports DOM or Node
 *  storage APIs; browser hosts pass createBrowserStorage(), native hosts
 *  pass their own implementation. All methods must be safe to call at any
 *  time; the session treats load failures as "no saved state" and save
 *  failures as best-effort. */
export interface SkinStorage {
  load(): string | null;
  save(raw: string): void;
  clear(): void;
}

export interface SkinVersionMeta {
  name: string;
  skin: string;
}

export interface CreateSkinSessionOptions {
  storage?: SkinStorage;
  versionLimit?: number;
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
  /** Validate + audit the current draft and store it as a named version.
   *  Throws on invalid name, duplicate name, schema error, or blocking
   *  audit findings. Oldest versions are dropped beyond the limit. */
  saveVersion(name: string): SkinVersionMeta[];
  /** Load a named version into the draft only; Apply keeps the audit gate.
   *  Throws when the version is missing or fails revalidation. */
  loadVersion(name: string): Config;
  /** Delete a named version. Returns false when it does not exist. */
  deleteVersion(name: string): boolean;
}

export function createSkinSession(initial?: Config, options?: CreateSkinSessionOptions): SkinSession;
