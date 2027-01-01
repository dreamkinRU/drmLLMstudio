export type DevSnapshot = {
  version?: 1;
  page?: unknown;
  tab?: unknown;
  promptText?: unknown;
  drawer?: unknown;
  consoleOpen?: unknown;
  modelSettingsOpen?: unknown;
  telemetryOpen?: unknown;
  railCollapsed?: unknown;
  active?: unknown;
  draft?: unknown;
  overrides?: unknown;
  draftOverrides?: unknown;
};

declare const process: { env: { NODE_ENV?: string } };

const storageKey = "drmLLMstudio.dev.snapshot";

export function devEnabled(): boolean {
  return typeof process !== "undefined" && process.env.NODE_ENV === "development";
}

export function readDevSnapshot(): DevSnapshot {
  if (!devEnabled()) return {};
  try {
    const raw = window.localStorage.getItem(storageKey);
    if (!raw || raw.length > 262144) return {};
    const value = JSON.parse(raw) as DevSnapshot;
    return value && typeof value === "object" && !Array.isArray(value) && value.version === 1 ? value : {};
  } catch {
    return {};
  }
}

export function writeDevSnapshot(snapshot: DevSnapshot): void {
  if (!devEnabled()) return;
  try {
    window.localStorage.setItem(storageKey, JSON.stringify({ ...readDevSnapshot(), ...snapshot, version: 1 }));
  } catch {
    return;
  }
}

export function devString(value: unknown, fallback: string, allowed?: readonly string[]): string {
  return typeof value === "string" && (!allowed || allowed.includes(value)) ? value : fallback;
}

export function devBoolean(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}
