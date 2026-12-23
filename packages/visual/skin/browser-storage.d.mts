import type { SkinStorage } from "./session.mjs";

/** localStorage-backed SkinStorage with an in-memory fallback when
 *  localStorage is unavailable (non-browser host, private mode, quota). */
export function createBrowserStorage(key?: string): SkinStorage;
