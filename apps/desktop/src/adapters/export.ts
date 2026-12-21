import { invoke } from "@tauri-apps/api/core";

// Keep the browser-download fallback in the UI when the host is unavailable.
export const saveTextFile = (name: string, content: string): Promise<string> =>
  invoke<string>("save_text_file", { name, content });
