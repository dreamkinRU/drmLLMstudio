import { invoke } from "@tauri-apps/api/core";
import {
  ADAPTER_CONTRACT_VERSION,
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
  } catch {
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
      // Host owns pagination and always uses a fixed page size of 20.
      return read<HistoryPage>("read_dialogue_page", { sessionId, after });
    },
    readGeneration: (generationId) =>
      read<HistoryRecord>("read_generation", { generationId }),
  };
}
