import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { UpdateResult, PreviewRelease } from "../platform/updates";

export const checkPortableUpdate = (): Promise<UpdateResult> =>
  invoke<UpdateResult>("check_portable_update");

export const listPreviewReleases = (): Promise<PreviewRelease[]> =>
  invoke<PreviewRelease[]>("list_preview_releases");

export const updatePortable = (tag?: string): Promise<UpdateResult> =>
  invoke<UpdateResult>("update_portable", tag ? { tag } : {});

/** Live download progress emitted by the backend: "fileName bytesDone totalBytes". */
export const onUpdateProgress = (callback: (payload: string) => void): Promise<() => void> =>
  listen<string>("portable-update-progress", event => callback(event.payload)).then(unlisten => unlisten);
