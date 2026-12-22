import { invoke } from "@tauri-apps/api/core";
import {
  ADAPTER_CONTRACT_VERSION,
  isAdapterError,
  type CoreAdapter,
  type StructuredError,
  type StatusResult,
  type HardwarePassport,
  type HistoryPage,
  type HistoryRecord,
} from "../../../../packages/visual/adapter";

async function read<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (reason) {
    // Preserve trusted host domain failures; only an untyped rejection is IPC.
    if (isAdapterError(reason)) throw reason;
    const error: StructuredError = {
      code: "transport.ipc_failed",
      category: "transport",
      operationId: command,
      message: "Desktop IPC request failed.",
      retry: "manual",
      stateImpact: "unknown",
      suggestedAction: "Retry the read manually.",
      diagnosticId: null,
    };
    throw error;
  }
}

export function createTauriAdapter(): CoreAdapter {
  return {
    contractVersion: ADAPTER_CONTRACT_VERSION,
    readStatus: () => read<StatusResult>("read_status"),
    readHardware: () => read<HardwarePassport>("read_hardware"),
    async readHistory(sessionId, limit, after) {
      if (!Number.isInteger(limit) || limit < 1 || limit > 20) {
        const error: StructuredError = {
          code: "contract.invalid_params",
          category: "contract",
          operationId: "read_dialogue_page",
          message: "History limit must be an integer between 1 and 20.",
          retry: "forbidden",
          stateImpact: "none",
          suggestedAction: "Provide a valid history limit.",
          diagnosticId: null,
        };
        throw error;
      }
      const page = await read<HistoryPage>("read_dialogue_page", { sessionId, after });
      // Contract §3.3: limit is the maximum number of entries returned.
      // Host page size (20) is an internal detail; truncate client-side and
      // resume after the last returned entry id.
      if (page.entries.length <= limit) {
        return page;
      }
      const entries = page.entries.slice(0, limit);
      return { entries, nextCursor: entries[entries.length - 1].generationId };
    },
    readGeneration: (generationId) =>
      read<HistoryRecord>("read_generation", { generationId }),
  };
}
