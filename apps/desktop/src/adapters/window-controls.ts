import { getCurrentWindow } from "@tauri-apps/api/window";

export function minimizeWindow(): void {
  void getCurrentWindow().minimize().catch(() => {});
}

export function toggleMaximizeWindow(): void {
  void getCurrentWindow().toggleMaximize().catch(() => {});
}

export function closeWindow(): void {
  void getCurrentWindow().close().catch(() => {});
}
