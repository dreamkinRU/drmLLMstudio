// Desktop composition root; never imported by Visual hooks or browser fixtures.
import type { ChatServices } from "../services";
import { coreAdapter } from "./index";
import { isNativeHost } from "./environment";
import { createSession, listSessions } from "./sessions";
import { readLegacyHistory } from "./legacy-history";
import { selectLocalModel, listLocalModels, configureLocalInference, generateLocal, cancelGeneration, readPerformance } from "./local-inference";
import { checkPortableUpdate, listPreviewReleases, updatePortable, onUpdateProgress } from "./updater";
import { saveTextFile } from "./export";
import { connectLocalStream } from "../localStream";

export const nativeChatServices: ChatServices = {
  core: coreAdapter, isNativeHost, createSession, listSessions, readLegacyHistory,
  selectLocalModel, listLocalModels, configureLocalInference, generateLocal,
  cancelGeneration, readPerformance, checkPortableUpdate, listPreviewReleases, updatePortable, onUpdateProgress,
  saveTextFile, connectLocalStream,
};
