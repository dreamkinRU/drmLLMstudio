import test from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";
import { build } from "esbuild";
import { follow, options, ready, serve, store } from "./live.mjs";

function session(t) {
  const dir = mkdtempSync(join(tmpdir(), "studio-dev-"));
  t.after(() => rmSync(dir, {recursive:true, force:true}));
  mkdirSync(join(dir, "source"));
  const write = fields => writeFileSync(join(dir, "ready.json"), JSON.stringify({
    project:"drmLLMstudio", origin:"https://github.com/dreamkinRU/drmLLMstudio.git",
    branch:"develop", sha:"a".repeat(40), configSha256:"b".repeat(64), state:"ready", ...fields
  }));
  write();
  return {dir, write};
}

function files(css="a", worker="w") {
  return ["app.js", "app.css", "render-worker.js"].map((path, i) =>
    ({path, contents:Buffer.from(["js", css, worker][i])}));
}

test("принимаются только маркеры готовой Studio и разрешённых веток", t => {
  const {dir, write} = session(t);
  assert.equal(ready(dir).branch, "develop");
  write({branch:"feature/voice-1"});
  assert.equal(ready(dir).branch, "feature/voice-1");
  for (const change of [{project:"drmBuildManager"}, {state:"updating"}, {origin:"https://example.org"},
    {branch:"main"}, {branch:"feature/../main"}, {branch:"feature/a.lock"}, {sha:"short"}, {configSha256:null}]) {
    write(change);
    assert.equal(ready(dir), null);
  }
  write();
  rmSync(join(dir, "source"), {recursive:true});
  symlinkSync(dir, join(dir, "source"), "junction");
  assert.equal(ready(dir), null);
});

test("замена исходников во время сборки и смена источника отклоняются", async t => {
  const {dir, write} = session(t);
  const bundles = store();
  let calls = 0;
  const tick = follow(dir, bundles, async () => {
    if (!calls++) write({state:"updating"});
    return {outputFiles:files()};
  });
  await tick();
  await tick();
  assert.equal(bundles.status().code, undefined);
  write({sha:"c".repeat(40)});
  await tick();
  await tick();
  assert.equal(bundles.status().source, "develop · cccccccc");
  write({branch:"feature/other"});
  await tick();
  write({configSha256:"e".repeat(64)});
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

test("перезагрузка JS откладывается при вводе и открытом диалоге", async () => {
  let focused = true, dialog = true, reloads = 0, tick, input;
  const browser = {
    document: {
      addEventListener:(name, fn) => { if (name === "input") input = fn; },
      documentElement:{dataset:{code:"old"}}, getElementById:()=>({}),
      activeElement:{matches:() => focused}, querySelector:q => q === "dialog[open]" && dialog ? {} : null
    },
    location:{reload:() => reloads++}, sessionStorage:{getItem:()=>null},
    setTimeout:fn => { tick = fn; },
    fetch:async () => ({ok:true, json:async () => ({code:"new"})})
  };
  await runInNewContext(readFileSync(new URL("./client.js",import.meta.url), "utf8"), browser);
  assert.equal(reloads, 0);
  focused = false;
  await tick();
  assert.equal(reloads, 0);
  dialog = false;
  const draft = {matches:()=>true, isConnected:true, value:"Мой текст"};
  input({target:draft});
  await tick();
  assert.equal(reloads, 0);
  draft.value = "";
  await tick();
  assert.equal(reloads, 1);
});

test("DEV собирает настоящий UI в памяти, сервер выдаёт только известные ресурсы", async t => {
  const bundles = store();
  const config = options(fileURLToPath(new URL("../../../", import.meta.url)));
  const result = await build({...config, metafile:true});
  assert.ok(Object.keys(result.metafile.inputs).some(path => path.endsWith("StudioApp.tsx")));
  assert.ok(!Object.keys(result.metafile.inputs).some(path => path.includes("@tauri-apps") || path.endsWith("native-services.ts")));
  bundles.publish(result.outputFiles, "test");
  const {server, prefix} = serve(bundles);
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  const base = "http://127.0.0.1:" + server.address().port + prefix;
  assert.equal((await fetch(base)).status, 200);
  assert.equal((await fetch(base + bundles.status().code + "/app.js")).status, 200);
  assert.equal((await fetch(base + "package.json")).status, 404);
  assert.equal((await fetch(base + "status", {headers:{Origin:"https://example.org"}})).status, 403);
  assert.equal((await fetch(base + "status", {method:"POST"})).status, 403);
});
