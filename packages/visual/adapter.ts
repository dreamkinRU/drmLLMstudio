// packages/visual/adapter.ts — platform-agnostic, NO Tauri/DOM/Node imports.
// Normative for v0.1.
//
// DTO types are ALREADY generated (PR #231, commit a8ee14d) in
// packages/contracts/enums.generated.ts: StatusResult, GpuInfo, HardwarePassport,
// HistoryRecord, HistoryPage, HistoryEntry, StructuredError, GenerationState.
// IMPORT them — never redeclare DTO interfaces locally.
//
// Import path from packages/visual/: "../contracts/enums.generated"
// (one level up, no ".ts" extension: project uses moduleResolution "Bundler",
// see apps/desktop/tsconfig.json; same style as main.tsx imports).

import type {
  StructuredError,
  StatusResult,
  HardwarePassport,
  HistoryRecord,
  HistoryPage,
} from "../contracts/enums.generated";

export type {
  StructuredError,
  StatusResult,
  HardwarePassport,
  HistoryRecord,
  HistoryPage,
} from "../contracts/enums.generated";

export const ADAPTER_CONTRACT_VERSION = "0.1" as const;

// ---- The adapter interface ----
export interface CoreAdapter {
  readonly contractVersion: typeof ADAPTER_CONTRACT_VERSION;

  /** Read-only. Maps to Tauri "read_status" (Command::GetStatus). */
  readStatus(): Promise<StatusResult>;

  /** Read-only. Maps to Tauri "read_hardware" (Command::HardwareSnapshot). */
  readHardware(): Promise<HardwarePassport>;

  /**
   * Read-only. Maps to Tauri "read_dialogue_page" → HistoryPage.
   * Host page size is fixed at 20; validate limit 1..=20 (see issue #234).
   */
  readHistory(sessionId: string, limit: number, after?: string): Promise<HistoryPage>;

  /** Read-only. Maps to Tauri "read_generation" (Command::ReadGeneration). */
  readGeneration(generationId: string): Promise<HistoryRecord>;
}

/** Every adapter method rejects with this shape, never a raw string. */
export type AdapterError = StructuredError;

/** Type guard for adapter errors. */
export function isAdapterError(e: unknown): e is AdapterError {
  return (
    typeof e === "object" && e !== null &&
    "code" in e && "category" in e && "operationId" in e &&
    "message" in e && "retry" in e && "stateImpact" in e
  );
}
