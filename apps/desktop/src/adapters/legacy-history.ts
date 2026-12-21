import { invoke } from "@tauri-apps/api/core";
import type { HistoryEntry } from "../../../../packages/contracts/enums.generated";

// Legacy command returns lightweight entries, unlike CoreAdapter.readHistory's
// full HistoryRecord page. Keep exact 101-entry pagination until UI migration.
export const readLegacyHistory = (sessionId: string, limit: number, after: string | null): Promise<HistoryEntry[]> =>
  invoke<HistoryEntry[]>("read_history", { sessionId, limit, after });
