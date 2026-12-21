import { createTauriAdapter } from "./tauri-adapter";

export const coreAdapter = createTauriAdapter();

export type {
  CoreAdapter,
  AdapterError,
  StructuredError,
  StatusResult,
  HardwarePassport,
  HistoryPage,
  HistoryRecord,
} from "../../../../packages/visual/adapter";
