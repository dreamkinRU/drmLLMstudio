import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const { outputFiles } = await build({
  entryPoints: [fileURLToPath(new URL("../src/models/catalogCache.ts", import.meta.url))],
  bundle: true,
  platform: "node",
  format: "esm",
  write: false,
});
const {
  CATALOG_CACHE_LIMIT,
  parseCatalogCache,
  readCatalogCache,
  writeCatalogCache,
} = await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0].contents).toString("base64")}`);

const candidate = {
  name: "fixture.gguf",
  path: "C:/models/fixture.gguf",
  sizeBytes: "1048576",
  catalog: {
    adapter: "ollama",
    name: "fixture/latest",
    revision: "latest",
    architecture: "llama",
    contextLength: 4096,
    layers: 32,
    parameterCount: "7000000000",
    fileType: 2,
    quantization: "Q4_K_M",
    declaredSha256: "a".repeat(64),
    declaredSizeBytes: "1048576",
  },
};

function storage() {
  const entries = new Map();
  return {
    read: (key, fallback) => entries.get(key) ?? fallback,
    save: (key, value) => entries.set(key, value),
  };
}

test("catalog cache round-trips read-only adapter metadata in its exact scope", () => {
  const { read, save } = storage();
  writeCatalogCache("C:/models", [candidate], save, 1_800_000_000_000);
  assert.deepEqual(readCatalogCache("C:/models", read), {
    version: 1,
    scope: "C:/models",
    savedAtUnixMs: 1_800_000_000_000,
    candidates: [candidate],
  });
  assert.equal(readCatalogCache("D:/other", read), null);
});

test("malformed, wrong-version, and invalid candidate caches fail closed", () => {
  const valid = JSON.stringify({ version: 1, scope: "scope", savedAtUnixMs: 1, candidates: [candidate] });
  assert.equal(parseCatalogCache(valid, "scope")?.candidates.length, 1);
  for (const raw of [
    "not json",
    "null",
    JSON.stringify({ version: 2, scope: "scope", savedAtUnixMs: 1, candidates: [] }),
    JSON.stringify({ version: 1, scope: "other", savedAtUnixMs: 1, candidates: [] }),
    JSON.stringify({ version: 1, scope: "scope", savedAtUnixMs: -1, candidates: [] }),
    JSON.stringify({ version: 1, scope: "scope", savedAtUnixMs: 1, candidates: [{ ...candidate, sizeBytes: "NaN" }] }),
    JSON.stringify({ version: 1, scope: "scope", savedAtUnixMs: 1, candidates: [{ ...candidate, catalog: { adapter: "cloud" } }] }),
  ]) {
    assert.equal(parseCatalogCache(raw, "scope"), null, raw);
  }
});

test("cache writes are bounded and denied storage never interrupts discovery", () => {
  const { read, save } = storage();
  writeCatalogCache("scope", Array.from({ length: CATALOG_CACHE_LIMIT + 20 }, (_, index) => ({
    ...candidate,
    path: `C:/models/${index}.gguf`,
    catalog: null,
  })), save, 10);
  assert.equal(readCatalogCache("scope", read)?.candidates.length, CATALOG_CACHE_LIMIT);
  const denied = () => { throw new Error("denied"); };
  assert.equal(readCatalogCache("scope", denied), null);
  assert.doesNotThrow(() => writeCatalogCache("scope", [candidate], denied, 10));
});
