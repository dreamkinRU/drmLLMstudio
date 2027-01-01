import test from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { follow, options, readEndpoint, ready, serve, store } from "./live.mjs";
import { requestRestart } from "./native.mjs";

function session(t) {
  const dir = mkdtempSync(join(tmpdir(), "studio-dev-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(join(dir, "source"));
  const write = fields => writeFileSync(join(dir, "ready.json"), JSON.stringify({
    project: "drmLLMstudio",
    origin: "https://github.com/dreamkinRU/drmLLMstudio.git",
    branch: "develop",
    sha: "a".repeat(40),
    configSha256: "b".repeat(64),
    state: "ready",
    ...fields,
  }));
  write();
  return { dir, write };
}

function files(css = "a", worker = "w") {
  return ["app.js", "app.css", "render-worker.js"].map((path, index) =>
    ({ path, contents: Buffer.from(["js", css, worker][index]) }));
}

async function listening(t, bundles, options = {}) {
  const { server, prefix } = serve(bundles, options);
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  const origin = "http://127.0.0.1:" + server.address().port;
  return { server, prefix, origin, base: origin + prefix };
}

test("принимаются только маркеры готовой Studio и разрешённых веток", t => {
  const { dir, write } = session(t);
  assert.equal(ready(dir).branch, "develop");
  write({ branch: "feature/voice-1" });
  assert.equal(ready(dir).branch, "feature/voice-1");
  for (const change of [{ project: "drmBuildManager" }, { state: "updating" }, { origin: "https://example.org" },
    { branch: "main" }, { branch: "feature/../main" }, { branch: "feature/a.lock" }, { sha: "short" }, { configSha256: null }]) {
    write(change);
    assert.equal(ready(dir), null);
  }
  write();
  rmSync(join(dir, "source"), { recursive: true });
  symlinkSync(dir, join(dir, "source"), "junction");
  assert.equal(ready(dir), null);
});

test("ready и endpoint отклоняют junction session и endpoint", t => {
  const { dir } = session(t);
  const linked = join(dir, "linked-session");
  symlinkSync(dir, linked, "junction");
  assert.equal(ready(linked), null);
  const target = join(dir, "endpoint-target");
  mkdirSync(target);
  symlinkSync(target, join(dir, "endpoint.json"), "junction");
  assert.equal(readEndpoint(dir), null);
});

test("замена исходников во время сборки и смена источника отклоняются", async t => {
  const { dir, write } = session(t);
  const bundles = store();
  let calls = 0;
  const tick = follow(dir, bundles, async () => {
    if (!calls++) write({ state: "updating" });
    return { outputFiles: files() };
  });
  await tick();
  await tick();
  assert.equal(bundles.status().code, undefined);
  write({ sha: "c".repeat(40) });
  await tick();
  await tick();
  assert.equal(bundles.status().source, "develop · cccccccc");
  write({ branch: "feature/other" });
  await tick();
  write({ configSha256: "e".repeat(64) });
  await tick();
  assert.equal(calls, 2);
});

test("CSS обновляется отдельно, ошибка сохраняет сборку, worker меняет код", () => {
  const bundles = store();
  bundles.publish(files(), "1");
  const first = bundles.status();
  bundles.publish(files("b"), "2");
  assert.equal(first.code, bundles.status().code);
  assert.notEqual(first.css, bundles.status().css);
  bundles.fail();
  assert.equal(bundles.status().error, true);
  assert.equal(bundles.get(first.code + "/app.js").toString(), "js");
  bundles.publish(files("b", "new worker"), "3");
  assert.notEqual(first.code, bundles.status().code);
  assert.equal(bundles.status().error, undefined);
});

test("DEV собирает browser fixture и native IPC из одних исходников", async () => {
  const root = fileURLToPath(new URL("../../../", import.meta.url));
  const browser = await build({ ...options(root), metafile: true });
  assert.ok(Object.keys(browser.metafile.inputs).some(path => path.endsWith("StudioApp.tsx")));
  assert.ok(!Object.keys(browser.metafile.inputs).some(path => path.includes("@tauri-apps") || path.endsWith("native-services.ts")));
  const native = await build({ ...options(root, "native"), metafile: true });
  assert.ok(Object.keys(native.metafile.inputs).some(path => path.includes("@tauri-apps")));
  assert.ok(Object.keys(native.metafile.inputs).some(path => path.endsWith("dev/native-services.ts")));
});

test("сервер выдаёт только известные ресурсы и разделяет browser/native CSP", async t => {
  const bundles = store();
  bundles.publish(files(), "test", { sourceAt: Date.now(), buildMs: 5 });
  const browser = await listening(t, bundles);
  assert.equal((await fetch(browser.base)).status, 200);
  assert.equal((await fetch(browser.base + "client-core.mjs")).status, 200);
  assert.equal((await fetch(browser.base + bundles.status().code + "/app.js")).status, 200);
  assert.equal((await fetch(browser.base + "package.json")).status, 404);
  assert.equal((await fetch(browser.base + "status", { headers: { Origin: "https://example.org" } })).status, 403);
  assert.equal((await fetch(browser.base + "status", { method: "POST" })).status, 403);
  assert.ok(!(await (await fetch(browser.base)).headers.get("content-security-policy")).includes("ipc:"));
  const native = await listening(t, bundles, { native: true });
  const csp = (await fetch(native.base)).headers.get("content-security-policy");
  assert.ok(csp.includes("connect-src 'self' ipc: http://ipc.localhost"));
});

test("loopback lifecycle, cooperative restart и metrics имеют негативные проверки", async t => {
  const bundles = store();
  bundles.publish(files(), "test", { sourceAt: Date.now(), buildMs: 5 });
  const { base, origin } = await listening(t, bundles, { native: true });
  const post = (path, body) => fetch(base + path, {
    method: "POST",
    headers: { Origin: origin, "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  assert.equal((await post("lifecycle", { busy: false, generating: false, native: true })).status, 204);
  assert.equal(bundles.lifecycle.connected, true);
  assert.deepEqual(requestRestart(bundles.lifecycle), { ok: true });
  assert.equal((await post("restart/accept", {})).status, 204);
  assert.equal(bundles.lifecycle.restartAccepted, true);
  assert.equal((await post("metrics", { kind: "component", source: "test", latencyMs: 25, buildMs: 5 })).status, 204);
  assert.equal(bundles.metrics().length, 1);
  assert.equal((await post("metrics", { kind: "component", latencyMs: -1, buildMs: 5 })).status, 400);
  assert.equal((await post("disconnect", {})).status, 204);
  assert.equal(bundles.lifecycle.connected, false);
  assert.equal((await fetch(base + "status", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: "{}",
  })).status, 403);
});

test("endpoint readback сохраняет origin и отклоняет повреждённые значения", t => {
  const { dir } = session(t);
  const value = { port: 4321, prefix: "/" + "a".repeat(32) + "/" };
  writeFileSync(join(dir, "endpoint.json"), JSON.stringify(value));
  assert.deepEqual(readEndpoint(dir), value);
  writeFileSync(join(dir, "endpoint.json"), JSON.stringify({ port: 0, prefix: "bad" }));
  assert.equal(readEndpoint(dir), null);
});
