import type { CatalogMetadata, ModelCandidate } from "./plan";

export const CATALOG_CACHE_KEY = "modelCatalogCache";
export const CATALOG_CACHE_VERSION = 1;
export const CATALOG_CACHE_LIMIT = 256;

export type CatalogCache = {
  version: typeof CATALOG_CACHE_VERSION;
  scope: string;
  savedAtUnixMs: number;
  candidates: ModelCandidate[];
};

const text = (value: unknown, limit: number) =>
  typeof value === "string" && value.length > 0 && value.length <= limit && !/[\u0000-\u001f\u007f]/.test(value)
    ? value
    : null;
const numeric = (value: unknown) =>
  typeof value === "string" && /^(0|[1-9][0-9]*)$/.test(value) && Number.isSafeInteger(Number(value)) ? value : null;
const count = (value: unknown) =>
  value === null || (typeof value === "number" && Number.isSafeInteger(value) && value >= 0) ? value : undefined;
const optionalText = (value: unknown, limit: number) => value === null ? null : text(value, limit) ?? undefined;

function catalogMetadata(value: unknown): CatalogMetadata | null {
  if (value === null || value === undefined) return null;
  if (!value || typeof value !== "object") return null;
  const item = value as Record<string, unknown>;
  if (item.adapter !== "ollama" && item.adapter !== "huggingFace" && item.adapter !== "lmStudio") return null;
  const name = optionalText(item.name, 256);
  const revision = optionalText(item.revision, 128);
  const architecture = optionalText(item.architecture, 256);
  const quantization = optionalText(item.quantization, 256);
  const parameterCount = item.parameterCount === null ? null : numeric(item.parameterCount) ?? undefined;
  const declaredSizeBytes = item.declaredSizeBytes === null ? null : numeric(item.declaredSizeBytes) ?? undefined;
  const declaredSha256 = item.declaredSha256 === null ? null : typeof item.declaredSha256 === "string" && /^[a-f0-9]{64}$/i.test(item.declaredSha256) ? item.declaredSha256 : undefined;
  const contextLength = count(item.contextLength);
  const layers = count(item.layers);
  const fileType = count(item.fileType);
  if (name === undefined || revision === undefined || architecture === undefined || quantization === undefined ||
      parameterCount === undefined || declaredSizeBytes === undefined || declaredSha256 === undefined ||
      contextLength === undefined || layers === undefined || fileType === undefined) return null;
  return {
    adapter: item.adapter,
    name,
    revision,
    architecture,
    contextLength,
    layers,
    parameterCount,
    fileType,
    quantization,
    declaredSha256,
    declaredSizeBytes,
  };
}

function modelCandidate(value: unknown): ModelCandidate | null {
  if (!value || typeof value !== "object") return null;
  const item = value as Record<string, unknown>;
  const name = text(item.name, 512);
  const path = text(item.path, 4096);
  const sizeBytes = numeric(item.sizeBytes);
  if (name === null || path === null || sizeBytes === null || Number(sizeBytes) <= 0) return null;
  if (item.catalog !== null && item.catalog !== undefined && catalogMetadata(item.catalog) === null) return null;
  return { name, path, sizeBytes, catalog: catalogMetadata(item.catalog) };
}

export function parseCatalogCache(raw: string | null, scope: string): CatalogCache | null {
  if (!raw) return null;
  try {
    const value = JSON.parse(raw) as Record<string, unknown>;
    if (value.version !== CATALOG_CACHE_VERSION || value.scope !== scope ||
        typeof value.savedAtUnixMs !== "number" || !Number.isSafeInteger(value.savedAtUnixMs) || value.savedAtUnixMs < 0 ||
        !Array.isArray(value.candidates) || value.candidates.length > CATALOG_CACHE_LIMIT) return null;
    const candidates = value.candidates.map(modelCandidate);
    if (candidates.some(candidate => candidate === null)) return null;
    return {
      version: CATALOG_CACHE_VERSION,
      scope,
      savedAtUnixMs: value.savedAtUnixMs,
      candidates: candidates as ModelCandidate[],
    };
  } catch {
    return null;
  }
}

export function readCatalogCache(
  scope: string,
  read: (key: string, fallback: string) => string,
): CatalogCache | null {
  try {
    return parseCatalogCache(read(CATALOG_CACHE_KEY, ""), scope);
  } catch {
    return null;
  }
}

export function writeCatalogCache(
  scope: string,
  candidates: ModelCandidate[],
  save: (key: string, value: string) => void,
  savedAtUnixMs = Date.now(),
): void {
  const value: CatalogCache = {
    version: CATALOG_CACHE_VERSION,
    scope,
    savedAtUnixMs,
    candidates: candidates.slice(0, CATALOG_CACHE_LIMIT),
  };
  try {
    save(CATALOG_CACHE_KEY, JSON.stringify(value));
  } catch {
    return;
  }
}
