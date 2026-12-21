// Feature-detect native IPC without triggering any operation.
// This remains inside the authorized desktop adapter boundary.
export function isNativeHost(): boolean {
  const internal = (window as unknown as {
    __TAURI_INTERNALS__?: { transformCallback?: unknown };
  }).__TAURI_INTERNALS__;
  return typeof internal?.transformCallback === "function";
}
