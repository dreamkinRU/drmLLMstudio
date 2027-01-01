import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const source = new URL("../src/platform/devState.ts", import.meta.url);

async function load(mode) {
  const compiled = await build({
    stdin: {
      contents: await readFile(source, "utf8"),
      resolveDir: fileURLToPath(new URL("../src/platform/", import.meta.url)),
      sourcefile: "devState.ts",
      loader: "ts",
    },
    bundle: true,
    format: "esm",
    platform: "browser",
    write: false,
    define: { "process.env.NODE_ENV": JSON.stringify(mode) },
  });
  const url = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString("base64")}`;
  return import(url);
}

function withStorage(storage, run) {
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", { configurable: true, writable: true, value: { localStorage: storage } });
  try {
    return run();
  } finally {
    if (descriptor) Object.defineProperty(globalThis, "window", descriptor);
    else delete globalThis.window;
  }
}

function storage() {
  const entries = new Map();
  return {
    entries,
    getItem: key => entries.get(key) ?? null,
    setItem: (key, value) => entries.set(key, value),
  };
}

test("WebView без глобального process сохраняет DEV и изолирует production", async () => {
  for (const mode of ["development", "production"]) {
    const module = await load(mode);
    const original = globalThis.process;
    try {
      globalThis.process = undefined;
      assert.equal(module.devEnabled(), mode === "development");
    } finally {
      globalThis.process = original;
    }
  }
});

test("DEV snapshot round-trip объединяет chat, panels и theme", async () => {
  const module = await load("development");
  const store = storage();
  withStorage(store, () => {
    assert.equal(module.devEnabled(), true);
    module.writeDevSnapshot({ page: "settings", promptText: "draft", drawer: true });
    module.writeDevSnapshot({ active: { schema: 1 }, railCollapsed: false });
    const value = module.readDevSnapshot();
    assert.equal(value.page, "settings");
    assert.equal(value.promptText, "draft");
    assert.equal(value.drawer, true);
    assert.equal(value.railCollapsed, false);
    assert.deepEqual(value.active, { schema: 1 });
    assert.equal(value.version, 1);
  });
  assert.ok(store.entries.has("drmLLMstudio.dev.snapshot"));
});

test("повреждённый snapshot и denied storage безопасно дают fallback", async () => {
  const module = await load("development");
  const store = storage();
  store.entries.set("drmLLMstudio.dev.snapshot", "{bad");
  withStorage(store, () => assert.deepEqual(module.readDevSnapshot(), {}));
  store.entries.set("drmLLMstudio.dev.snapshot", JSON.stringify({ version: 2, page: "settings" }));
  withStorage(store, () => assert.deepEqual(module.readDevSnapshot(), {}));
  withStorage({
    getItem() { throw new Error("denied"); },
    setItem() { throw new Error("denied"); },
  }, () => {
    assert.deepEqual(module.readDevSnapshot(), {});
    assert.doesNotThrow(() => module.writeDevSnapshot({ page: "chat" }));
  });
});

test("production не читает и не записывает DEV snapshot", async () => {
  const module = await load("production");
  let calls = 0;
  withStorage({
    getItem() { calls++; return null; },
    setItem() { calls++; },
  }, () => {
    assert.equal(module.devEnabled(), false);
    assert.deepEqual(module.readDevSnapshot(), {});
    module.writeDevSnapshot({ page: "settings" });
  });
  assert.equal(calls, 0);
});

test("примитивы snapshot проверяют тип и allowed values", async () => {
  const module = await load("development");
  assert.equal(module.devString("chat", "overview", ["chat", "overview"]), "chat");
  assert.equal(module.devString("invalid", "chat", ["chat", "overview"]), "chat");
  assert.equal(module.devString(1, "fallback"), "fallback");
  assert.equal(module.devBoolean(false, true), false);
  assert.equal(module.devBoolean("false", true), true);
});

test("после перезапуска DEV восстанавливает Голос и Модели", async () => {
  const module = await load("development");
  withStorage(storage(), () => {
    for (const page of ["chat", "overview", "settings", "obs", "voice", "models"]) {
      module.writeDevSnapshot({ page });
      assert.equal(module.devPage(module.readDevSnapshot().page), page);
    }
    for (const unknown of [null, {}, "removed"]) assert.equal(module.devPage(unknown), "chat");
  });
});
