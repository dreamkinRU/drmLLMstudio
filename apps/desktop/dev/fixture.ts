import { createFixtureAdapter } from "../../../packages/visual/adapter-fixture";
import type { ChatServices } from "../src/services";

async function unavailable(): Promise<never> {
  throw new Error("DEV работает в браузере без нативных операций");
}

// Только для изолированной точки входа DEV. Без IPC, обновлений и реальной истории.
export const nativeChatServices: ChatServices = {
  core: createFixtureAdapter(),
  isNativeHost: () => false,
  listSessions: async () => ["fixture-session"],
  readLegacyHistory: async () => [],
  createSession: unavailable,
  selectLocalModel: unavailable,
  listLocalModels: unavailable,
  configureLocalInference: unavailable,
  generateLocal: unavailable,
  cancelGeneration: unavailable,
  readPerformance: unavailable,
  checkPortableUpdate: unavailable,
  listPreviewReleases: unavailable,
  updatePortable: unavailable,
  onUpdateProgress: unavailable,
  saveTextFile: unavailable,
  connectLocalStream: unavailable,
};

export const invoke = unavailable;
export function getCurrentWindow(): never {
  throw new Error("DEV работает в браузере");
}
