// Explicit browser fixture: no native GGUF, Tauri IPC or updater side effects.
import { createFixtureAdapter, fixtureRecords } from "../../../packages/visual/adapter-fixture";
import type { ChatServices } from "./services";

const unsupported = async (): Promise<never> => {
  throw Error("[fixture] This operation requires the native Windows host.");
};

export function createFixtureServices(): ChatServices {
  return {
    fixture: true,
    core: createFixtureAdapter(),
    isNativeHost: () => false,
    createSession: unsupported,
    listSessions: async () => ["fixture-session"],
    readLegacyHistory: async (sessionId, limit, after) => {
      if (sessionId !== "fixture-session") throw Error("[fixture] Unknown session.");
      const index = after ? fixtureRecords.findIndex(item => item.generationId === after) : -1;
      if (after && index < 0) throw Error("[fixture] Unknown cursor.");
      return fixtureRecords.slice(index + 1, index + 1 + limit).map(
        ({generationId, state, persistedSeq}) => ({generationId, state, persistedSeq}),
      );
    },
    selectLocalModel: unsupported,
    listLocalModels: unsupported,
    configureLocalInference: unsupported,
    generateLocal: unsupported,
    cancelGeneration: unsupported,
    checkPortableUpdate: unsupported,
    listPreviewReleases: unsupported,
    updatePortable: unsupported,
    saveTextFile: unsupported,
    connectLocalStream: unsupported,
  };
}
