import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

// Exercise the production module rather than reproducing its storage logic.
const source = new URL("../src/platform/preferences.ts", import.meta.url);
const compiled = await build({
  stdin: {
    contents: await readFile(source, "utf8"),
    resolveDir: fileURLToPath(new URL("../src/platform/", import.meta.url)),
    sourcefile: "preferences.ts",
    loader: "ts",
  },
  bundle: true,
  format: "esm",
  platform: "browser",
  write: false,
});
const moduleUrl = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString("base64")}`;
const { readLocalPreference, saveLocalPreference } = await import(moduleUrl);

function withStorage(storage, run) {
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", {
    configurable: true,
    writable: true,
    value: { localStorage: storage },
  });
  try {
    return run();
  } finally {
    if (descriptor) Object.defineProperty(globalThis, "window", descriptor);
    else delete globalThis.window;
  }
}

test("preferences use the drmLLMstudio prefix and round-trip persisted values", () => {
  const entries = new Map();
  const calls = [];
  const storage = {
    getItem(key) {
      calls.push(["get", key]);
      return entries.has(key) ? entries.get(key) : null;
    },
    setItem(key, value) {
      calls.push(["set", key, value]);
      entries.set(key, value);
    },
  };
  withStorage(storage, () => {
    assert.equal(readLocalPreference("mode", "fallback"), "fallback");
    saveLocalPreference("mode", "vulkan");
    assert.equal(readLocalPreference("mode", "fallback"), "vulkan");
    assert.equal(readLocalPreference("empty", "default"), "default");
  });
  assert.deepEqual(calls, [
    ["get", "drmLLMstudio.mode"],
    ["set", "drmLLMstudio.mode", "vulkan"],
    ["get", "drmLLMstudio.mode"],
    ["get", "drmLLMstudio.empty"],
  ]);
});

test("missing and empty stored values use fallback", () => {
  withStorage({ getItem: () => null }, () => {
    assert.equal(readLocalPreference("missing", "safe"), "safe");
  });
  withStorage({ getItem: () => "" }, () => {
    assert.equal(readLocalPreference("empty", "safe"), "safe");
  });
});

test("denied getItem falls back without throwing", () => {
  withStorage({ getItem() { throw new Error("storage denied"); } }, () => {
    assert.equal(readLocalPreference("mode", "cpu"), "cpu");
  });
});

test("denied setItem does not interrupt inference settings", () => {
  withStorage({ setItem() { throw new Error("quota denied"); } }, () => {
    assert.doesNotThrow(() => saveLocalPreference("mode", "vulkan"));
  });
});

test("unavailable window also degrades safely and restores original global", () => {
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, "window");
  try {
    delete globalThis.window;
    assert.equal(readLocalPreference("mode", "fallback"), "fallback");
    assert.doesNotThrow(() => saveLocalPreference("mode", "cpu"));
  } finally {
    if (descriptor) Object.defineProperty(globalThis, "window", descriptor);
    else delete globalThis.window;
  }
});
