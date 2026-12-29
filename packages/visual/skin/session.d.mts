import type { Config, Finding } from "../runtime.mjs";
import type { LayoutState } from "./layout.mjs";

export interface SkinSessionSnapshot {
  active: Config;
  draft: Config;
  canRestore: boolean;
  versions: SkinVersionMeta[];
  layout: LayoutState;
  layoutDraft: LayoutState;
  canUndoLayout: boolean;
  canRedoLayout: boolean;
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
  /** Initial workspace layout companion. Persisted alongside the active
   *  config in the same storage envelope; older payloads without a layout
   *  field are read as the default layout. */
  layout?: LayoutState;
}

export interface SkinSession {
  current(): SkinSessionSnapshot;
  edit(transform: (draft: Config) => Config): Config;
  preview(): Config;
  cancel(): Config;
  resetDraft(): Config;
  importDraft(raw: string): Config;
  exportDraft(kind?: "skin" | "workspace" | "all"): string;
  /** Edit the workspace layout draft. Each successful edit is one undo step.
   *  Throws when the transform produces an invalid, overlapping or locked
   *  layout. Apply promotes the layout draft together with the skin draft. */
  editLayout(transform: (layoutDraft: LayoutState) => LayoutState): LayoutState;
  undoLayout(): LayoutState;
  redoLayout(): LayoutState;
  exportLayoutDraft(): string;
  importLayoutDraft(raw: string): LayoutState;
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
