import test from "node:test";
import assert from "node:assert/strict";
import { createClient } from "./client-core.mjs";

function fixture(options = {}) {
  const dataset = { code: "", css: "", native: options.native ? "true" : "false", nativeLabel: "main" };
  const badge = { textContent: "" };
  const root = { replacements: 0, replaceChildren() { this.replacements++; } };
  const listeners = {};
  const windowListeners = {};
  const calls = { fetch: [], modules: [], mount: [], unmount: [], invoke: [], events: [], timers: [] };
  const stop = { disabled: true };
  let dialog = null;
  let focus = false;
  let hasFocus = false;
  let earlyGenerating = false;
  let style = null;
  const makeStyle = () => ({
    cloneNode() { return makeStyle(); },
    after(fresh) { style = fresh; queueMicrotask(() => fresh.onload()); },
    remove() { if (style === this) style = null; },
  });
  const document = {
    documentElement: { dataset },
    title: "",
    activeElement: { matches: () => focus },
    hasFocus: () => hasFocus,
    getElementById: id => id === "dev" ? badge : id === "root" ? root : id === "style" ? style : null,
    querySelector: selector => selector === '[aria-label="Остановить генерацию"]' ? stop : selector === "dialog[open]" ? dialog : null,
    querySelectorAll: selector => selector === "button" && earlyGenerating ? [{ textContent: "Генерация…" }] : [],
    addEventListener: (name, callback) => { listeners[name] = callback; },
    createElement: () => makeStyle(),
    head: { append: fresh => { style = fresh; queueMicrotask(() => fresh.onload()); } },
  };
  const window = {
    __TAURI_INTERNALS__: options.native ? {
      invoke: async (...args) => {
        calls.invoke.push(args);
        if (options.closeFails) throw new Error("close failed");
      },
    } : undefined,
    dispatchEvent: event => calls.events.push(event.type),
    addEventListener: (name, callback) => { windowListeners[name] = callback; },
  };
  const modules = new Map();
  const module = name => {
    if (!modules.has(name)) modules.set(name, {
      mount: () => calls.mount.push(name),
      unmount: () => calls.unmount.push(name),
    });
    return modules.get(name);
  };
  const fetch = async (path, init = {}) => {
    calls.fetch.push({ path, init });
    if (path === "./status" && options.status) return options.status();
    return { ok: true, json: async () => ({}) };
  };
  const client = createClient({
    document,
    window,
    fetch,
    loadModule: async path => {
      calls.modules.push(path);
      if (options.failModule === path) throw new Error("bad module");
      return module(path);
    },
    now: () => 1000,
    setTimeout: (callback, milliseconds) => calls.timers.push({ callback, milliseconds }),
    requestAnimationFrame: callback => callback(),
    Event: class { constructor(type) { this.type = type; } },
  });
  return {
    client, calls, dataset, badge, root, listeners, windowListeners, module,
    setGenerating: value => { stop.disabled = !value; },
    setEarlyGenerating: value => { earlyGenerating = value; },
    setDialog: value => { dialog = value ? {} : null; },
    setFocus: value => { focus = value; },
    setHasFocus: value => { hasFocus = value; },
    input: target => listeners.input({ target }),
  };
}

const next = (code, sourceAt = 900) => ({ code, css: code + "-css", source: code, sourceAt, buildMs: 10 });

test("React module монтируется и заменяется без перезагрузки документа", async () => {
  const f = fixture();
  assert.equal(await f.client.swapComponent(next("one")), "applied");
  assert.equal(await f.client.swapComponent(next("two", 950)), "applied");
  assert.deepEqual(f.calls.mount, ["./one/app.js", "./two/app.js"]);
  assert.deepEqual(f.calls.unmount, ["./one/app.js"]);
  assert.equal(f.dataset.code, "two");
  assert.equal(f.root.replacements, 2);
  assert.ok(f.calls.events.includes("drm-dev-flush"));
  const metric = f.calls.fetch.find(call => call.path === "./metrics");
  assert.equal(JSON.parse(metric.init.body).latencyMs, 100);
});

test("component update ждёт генерацию и несохранённый ввод, prompt snapshot не блокирует", async () => {
  const f = fixture();
  await f.client.swapComponent(next("one"));
  f.setGenerating(true);
  assert.equal(await f.client.swapComponent(next("two")), "deferred");
  f.setGenerating(false);
  f.setEarlyGenerating(true);
  assert.equal(await f.client.swapComponent(next("two")), "deferred");
  f.setEarlyGenerating(false);
  const draft = {
    value: "unsaved",
    isConnected: true,
    matches: selector => selector.includes("textarea") && !selector.includes("Ввод сообщения"),
  };
  f.input(draft);
  assert.equal(await f.client.swapComponent(next("two")), "deferred");
  draft.value = "";
  const prompt = {
    value: "saved prompt",
    isConnected: true,
    matches: selector => selector.includes("textarea"),
  };
  f.input(prompt);
  assert.equal(await f.client.swapComponent(next("two")), "applied");
  assert.equal(f.calls.mount.at(-1), "./two/app.js");
});

test("ошибочный module откатывается к предыдущему и не повторяется бесконечно", async () => {
  const f = fixture({ failModule: "./two/app.js" });
  await f.client.swapComponent(next("one"));
  assert.equal(await f.client.swapComponent(next("two")), "failed");
  assert.equal(f.client.active(), f.module("./one/app.js"));
  assert.equal(f.dataset.code, "one");
  assert.equal(f.client.failed(), "two");
  const loads = f.calls.modules.length;
  assert.equal(await f.client.swapComponent(next("two")), "failed");
  assert.equal(f.calls.modules.length, loads);
});

test("CSS применяется отдельно и измеряется", async () => {
  const f = fixture();
  await f.client.swapCss(next("style", 800));
  assert.equal(f.dataset.css, "style-css");
  const metric = f.calls.fetch.find(call => call.path === "./metrics");
  assert.equal(JSON.parse(metric.init.body).kind, "css");
  assert.equal(JSON.parse(metric.init.body).latencyMs, 200);
});

test("restart блокируется во время генерации и подтверждается через Tauri close", async () => {
  const f = fixture({ native: true });
  f.setGenerating(true);
  await f.client.restart();
  assert.ok(f.calls.fetch.some(call => call.path === "./restart/block"));
  assert.equal(f.calls.invoke.length, 0);
  f.setGenerating(false);
  await f.client.restart();
  assert.ok(f.calls.fetch.some(call => call.path === "./restart/accept"));
  assert.deepEqual(f.calls.invoke[0], ["plugin:window|close", { label: "main" }]);
});

test("неудачный Tauri close снимает подтверждение restart", async () => {
  const f = fixture({ native: true, closeFails: true });
  await f.client.restart();
  assert.equal(f.calls.invoke.length, 1);
  assert.equal(f.calls.fetch.filter(call => call.path === "./restart/block").length, 1);
});

test("restartRequired показывается в DEV badge", async () => {
  const f = fixture({
    status: () => ({
      ok: true,
      json: async () => ({ ...next("ready"), restartRequired: "core", lastLatencyMs: null }),
    }),
  });
  await f.client.update();
  assert.match(f.badge.textContent, /core restart/);
  assert.match(f.badge.textContent, /нажмите r/);
});

test("native build error и verified pending разделяются в DEV badge", async () => {
  const failed = fixture({
    status: () => ({
      ok: true,
      json: async () => ({ ...next("ready"), restartRequired: "shell", buildError: "compile failed", lastLatencyMs: null }),
    }),
  });
  await failed.client.update();
  assert.match(failed.badge.textContent, /ошибка shell сборки/);
  assert.match(failed.badge.textContent, /предыдущая версия сохранена/);
  const ready = fixture({
    status: () => ({
      ok: true,
      json: async () => ({ ...next("ready"), restartRequired: "core", restartPrepared: true, lastLatencyMs: null }),
    }),
  });
  await ready.client.update();
  assert.match(ready.badge.textContent, /проверенная core сборка ждёт безопасный restart/);
});

test("polling восстанавливает соединение после недоступности status", async () => {
  let online = false;
  const f = fixture({
    status: () => {
      if (!online) throw new Error("offline");
      return { ok: true, json: async () => ({ ...next("ready"), lastLatencyMs: null }) };
    },
  });
  await f.client.update();
  assert.match(f.badge.textContent, /нет связи/);
  assert.equal(f.calls.timers[0].milliseconds, 500);
  online = true;
  await f.calls.timers[0].callback();
  assert.deepEqual(f.calls.mount, ["./ready/app.js"]);
  assert.match(f.badge.textContent, /ready/);
});

test("DEV индикатор показывает ветку, SHA и версию из status", async () => {
  const sha = "a".repeat(40);
  const f = fixture({
    status: () => ({
      ok: true,
      json: async () => ({ ...next("ready"), branch: "develop", sha, version: "0.1.51", lastLatencyMs: null }),
    }),
  });
  await f.client.update();
  assert.match(f.badge.textContent, /develop/);
  assert.match(f.badge.textContent, /aaaaaaaa/);
  assert.match(f.badge.textContent, /0\.1\.51/);
  assert.equal(f.badge.title, `DEV develop · ${sha} · 0.1.51`);
});

test("смена ветки источника показывается без применения чужого bundle", async () => {
  const f = fixture({
    status: () => ({
      ok: true,
      json: async () => ({
        ...next("ready"), branch: "develop", sha: "a".repeat(40), lastLatencyMs: null,
        mismatch: { branch: "feature/other", pinnedBranch: "develop", configChanged: false, contract: null, pinnedContract: null },
      }),
    }),
  });
  await f.client.update();
  assert.match(f.badge.textContent, /feature\/other/);
  assert.match(f.badge.textContent, /отдельную DEV-сессию/);
  assert.deepEqual(f.calls.mount, []);
});
