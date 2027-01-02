import test from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import { cpSync, existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { buildAddressed, follow, options, readEndpoint, readVersion, ready, serve, store } from "./live.mjs";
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

test("повторные атомарные замены ready передаются supervisor даже без fs.watch", async t => {
  const { renameSync } = await import("node:fs");
  const { dir, write } = session(t);
  let changes = 0;
  const tick = follow(dir, store(), async () => ({ outputFiles: files() }), "native", () => changes++);
  for (const letter of ["a", "b", "c"]) {
    const sha = letter.repeat(40);
    mkdirSync(join(dir, "worktrees", sha), { recursive: true });
    write({ sha, kind: "native", contract: "dbm-dev-contract-v2", sourcePath: "worktrees/" + sha, changedPaths: [] });
    const path = join(dir, "ready.json");
    writeFileSync(path + ".tmp", readFileSync(path));
    renameSync(path + ".tmp", path);
    await tick();
    await tick();
    assert.equal(JSON.parse(readFileSync(join(dir, "running.json"))).readySha, sha);
  }
  assert.equal(changes, 3);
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

test("contract v2 frontend публикует running только после digest и сохраняет pending при ошибке", async t => {
  const { dir, write } = session(t);
  const sha = "a".repeat(40);
  const source = join(dir, "worktrees", sha);
  mkdirSync(source, { recursive: true });
  writeFileSync(join(source, "fixture.txt"), "source");
  write({
    contract: "dbm-dev-contract-v2", sourcePath: `worktrees/${sha}`,
    kind: "frontend", changedPaths: ["apps/desktop/src/StudioApp.tsx"],
  });
  const bundles = store();
  const tick = follow(dir, bundles, async () => ({ outputFiles: files() }));
  await tick();
  const running = JSON.parse(readFileSync(join(dir, "running.json"), "utf8"));
  assert.equal(running.schema, "dbm-dev-running-v1");
  assert.equal(running.contract, "dbm-dev-contract-v2");
  assert.equal(running.state, "running");
  assert.equal(running.kind, "frontend");
  assert.equal(running.sourceSha, sha);
  assert.match(running.bundleSha256, /^[a-f0-9]{64}$/);
  assert.match(running.cssSha256, /^[a-f0-9]{64}$/);
  assert.equal(bundles.status().error, undefined);

  const failing = follow(dir, bundles, async () => { throw new Error("synthetic esbuild failure"); });
  await failing();
  const pending = JSON.parse(readFileSync(join(dir, "running.json"), "utf8"));
  assert.equal(pending.state, "pending");
  assert.ok(pending.generation > running.generation);
  assert.equal(pending.error, "synthetic esbuild failure");
  assert.equal(bundles.status().error, true);
});

test("contract v2 stale frontend result не публикует running status", async t => {
  const { dir, write } = session(t);
  const sha = "a".repeat(40);
  const source = join(dir, "worktrees", sha);
  mkdirSync(source, { recursive: true });
  write({
    contract: "dbm-dev-contract-v2", sourcePath: `worktrees/${sha}`,
    kind: "frontend", changedPaths: [],
  });
  const bundles = store();
  let calls = 0;
  const tick = follow(dir, bundles, async () => {
    if (!calls++) write({ state: "updating" });
    return { outputFiles: files() };
  });
  await tick();
  assert.equal(bundles.status().code, undefined);
  assert.equal(existsSync(join(dir, "running.json")), false);
});

test("readVersion читает версию из tauri.conf.json, package.json и Cargo.toml", t => {
  const dir = mkdtempSync(join(tmpdir(), "studio-version-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  assert.equal(readVersion(dir), null);
  const tauri = join(dir, "apps/desktop/src-tauri");
  mkdirSync(tauri, { recursive: true });
  writeFileSync(join(tauri, "Cargo.toml"), "[package]\nname = \"drm\"\nversion = \"0.2.0\"\n");
  assert.equal(readVersion(dir), "0.2.0");
  writeFileSync(join(dir, "apps/desktop/package.json"), JSON.stringify({ version: "0.3.0" }));
  assert.equal(readVersion(dir), "0.3.0");
  writeFileSync(join(tauri, "tauri.conf.json"), JSON.stringify({ version: "0.1.51" }));
  assert.equal(readVersion(dir), "0.1.51");
  writeFileSync(join(tauri, "tauri.conf.json"), "{bad");
  assert.equal(readVersion(dir), "0.3.0");
  writeFileSync(join(dir, "apps/desktop/package.json"), JSON.stringify({ version: 42 }));
  assert.equal(readVersion(dir), "0.2.0");
});

test("DEV status публикует ветку, SHA и версию для индикатора", async t => {
  const { dir, write } = session(t);
  const sha = "a".repeat(40);
  const source = join(dir, "worktrees", sha);
  mkdirSync(join(source, "apps/desktop/src-tauri"), { recursive: true });
  writeFileSync(join(source, "apps/desktop/src-tauri/tauri.conf.json"), JSON.stringify({ version: "0.1.51" }));
  write({
    contract: "dbm-dev-contract-v2", sourcePath: `worktrees/${sha}`,
    kind: "frontend", changedPaths: ["apps/desktop/src/StudioApp.tsx"],
  });
  const bundles = store();
  const tick = follow(dir, bundles, async () => ({ outputFiles: files() }));
  await tick();
  const status = bundles.status();
  assert.equal(status.branch, "develop");
  assert.equal(status.sha, sha);
  assert.equal(status.version, "0.1.51");
  assert.equal(status.mismatch, undefined);
  assert.equal(status.source, "develop · aaaaaaaa");
});

test("смена ветки или конфигурации видна как mismatch без пересборки и смешивания", async t => {
  const { dir, write } = session(t);
  const bundles = store();
  let calls = 0;
  const tick = follow(dir, bundles, async () => {
    calls++;
    return { outputFiles: files() };
  });
  await tick();
  assert.equal(calls, 1);
  assert.equal(bundles.status().mismatch, undefined);
  write({ branch: "feature/other" });
  await tick();
  assert.equal(calls, 1);
  assert.equal(bundles.status().mismatch.branch, "feature/other");
  assert.equal(bundles.status().mismatch.pinnedBranch, "develop");
  assert.equal(bundles.status().mismatch.configChanged, false);
  write({ configSha256: "e".repeat(64) });
  await tick();
  assert.equal(calls, 1);
  assert.equal(bundles.status().mismatch.configChanged, true);
  write({ sha: "c".repeat(40) });
  await tick();
  assert.equal(calls, 2);
  assert.equal(bundles.status().mismatch, undefined);
  assert.equal(bundles.status().sha, "c".repeat(40));
});

test("addressed worktree builds real frontend with trusted dependencies", async t => {
  const { dir } = session(t);
  const root = fileURLToPath(new URL("../../../", import.meta.url));
  const source = join(dir, "worktrees", "a".repeat(40));
  for (const part of ["apps/desktop/dev", "apps/desktop/src", "packages/visual"]) {
    cpSync(join(root, part), join(source, part), { recursive: true,
      filter: path => !path.split(/[\\/]/).includes("node_modules") });
  }
  // A separate worktree can inherit untrusted dependencies from its session parent.
  // These packages must never shadow the trusted Studio installation.
  for (const name of ["react", "react-dom", "scheduler"]) {
    const shadow = join(dir, "node_modules", name);
    mkdirSync(shadow, { recursive: true });
    writeFileSync(join(shadow, "package.json"), JSON.stringify({
      name, version: "0.0.0", main: "poison.js",
    }));
    writeFileSync(join(shadow, "poison.js"), 'throw new Error("untrusted ancestor package");');
  }
  for (const mode of ["browser", "native"]) {
    let profile = null;
    const result = await buildAddressed(source, mode, value => { profile = value; }, true);
    assert.equal(profile.mode, mode);
    assert.equal(profile.success, true);
    assert.ok(profile.fileChecks > 0);
    assert.ok(profile.packageResolves > 0);
    for (const name of ["optionsMs", "esbuildMs", "pathCheckMs", "packageResolveMs"]) {
      assert.ok(Number.isInteger(profile[name]) && profile[name] >= 0);
    }
    assert.ok(!JSON.stringify(profile).includes(dir), "build metrics must not include private session paths");
    t.diagnostic("addressed Windows " + mode + " " + JSON.stringify(profile));
    assert.ok(!Object.keys(result.metafile.inputs).some(path => path.includes("poison.js")),
      "DEV must not bundle ancestor node_modules");
    assert.ok(result.outputFiles.some(file => file.path.endsWith("app.js")));
    assert.ok(Object.keys(result.metafile.inputs).some(path => path.endsWith("StudioApp.tsx")));
    assert.equal(Object.keys(result.metafile.inputs).some(path => path.endsWith("native-services.ts")), mode === "native");
  }
  // A malicious relative import from the worktree must still be rejected.
  writeFileSync(join(dir, "outside.js"), 'export const breach = true;');
  const app = join(source, "apps/desktop/src/StudioApp.tsx");
  writeFileSync(app, 'import "../../../../../outside.js";\n' + readFileSync(app, "utf8"));
  await assert.rejects(build(options(source)), /Импорт вне источников DEV/);
});
