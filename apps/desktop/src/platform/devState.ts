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
  inferenceSettings?: unknown;
  threadScroll?: unknown;
};

declare const process: { env: { NODE_ENV?: string } };

const storageKey = "drmLLMstudio.dev.snapshot";

export function devEnabled(): boolean {
  return process.env.NODE_ENV === "development";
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

export function devNumber(value: unknown, fallback: number, min: number, max: number): number {
  return typeof value === "number" && Number.isFinite(value) && value >= min && value <= max ? value : fallback;
}

export type DevInference = {
  backend: "cpu" | "auto" | "vulkan";
  context: number;
  maxNewTokens: number;
  threads: number;
  gpuLayers: number;
  responseMode: "model_default" | "fast";
};

const devBackends: readonly unknown[] = ["cpu", "auto", "vulkan"];
const devResponseModes: readonly unknown[] = ["model_default", "fast"];

export function devInference(value: unknown, fallback: DevInference): DevInference {
  if (!value || typeof value !== "object" || Array.isArray(value)) return fallback;
  const item = value as Record<string, unknown>;
  const context = devNumber(item.context, fallback.context, 512, 1048576);
  return {
    backend: devBackends.includes(item.backend) ? item.backend as DevInference["backend"] : fallback.backend,
    context,
    maxNewTokens: devNumber(item.maxNewTokens, fallback.maxNewTokens, 1, context),
    threads: devNumber(item.threads, fallback.threads, 1, 256),
    gpuLayers: devNumber(item.gpuLayers, fallback.gpuLayers, 0, 4096),
    responseMode: devResponseModes.includes(item.responseMode) ? item.responseMode as DevInference["responseMode"] : fallback.responseMode,
  };
}

export function devScroll(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 100000000 ? Math.round(value) : null;
}

const pages = ["chat", "overview", "settings", "obs", "voice", "models"] as const;
export type StudioPage = typeof pages[number];

export function devPage(value: unknown): StudioPage {
  return pages.find(page => page === value) ?? "chat";
}
