import { nativeChatServices as desktopServices } from "../src/adapters/native-services";
import type { ChatServices } from "../src/services";

async function unavailable(): Promise<never> {
  throw new Error("Операция недоступна в изолированном DEV");
}

export const nativeChatServices: ChatServices = {
  ...desktopServices,
  checkPortableUpdate: async () => ({ status: "disabled", message: "DEV · Stable updater отключён", version: null }),
  listPreviewReleases: unavailable,
  updatePortable: unavailable,
  onUpdateProgress: unavailable,
  saveTextFile: unavailable,
};
