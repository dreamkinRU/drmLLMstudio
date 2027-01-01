import test from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import {
  acceptRestart,
  blockRestart,
  classifyChange,
  createNativeSupervisor,
  finishLifecycle,
  lifecycleState,
  markChanged,
  requestRestart,
  updateLifecycle,
  validateNativeUrl,
} from "./native.mjs";

const url = "http://127.0.0.1:4321/" + "a".repeat(32) + "/";

test("изменения разделяются на frontend, shell и Core", () => {
  assert.equal(classifyChange("apps/desktop/src/StudioApp.tsx"), "frontend");
  assert.equal(classifyChange("packages/visual/skin/SkinStudio.tsx"), "frontend");
  assert.equal(classifyChange("apps/desktop/src-tauri/src/main.rs"), "shell");
  assert.equal(classifyChange("apps/desktop/src-tauri/Cargo.lock"), "shell");
  assert.equal(classifyChange("crates/drm-composition/src/lib.rs"), "core");
  assert.equal(classifyChange("Cargo.lock"), "core");
  assert.equal(classifyChange("docs/DEV_LIVE.md"), "none");
  const state = lifecycleState();
  state.restartRequested = true;
  state.restartAccepted = true;
  assert.equal(markChanged(state, "crates/drm-composition/src/lib.rs"), "core");
  assert.equal(state.restartRequired, "core");
  assert.equal(state.restartRequested, false);
  assert.equal(state.restartAccepted, false);
});

test("restart требует свежего idle native lifecycle", () => {
  const state = lifecycleState();
  assert.equal(requestRestart(state, 1000).ok, false);
  assert.equal(updateLifecycle(state, { busy: true, generating: true, native: true }, 1000), true);
  assert.equal(requestRestart(state, 1000).ok, false);
  updateLifecycle(state, { busy: false, generating: false, native: true }, 1000);
  assert.equal(requestRestart(state, 6001).ok, false);
  assert.deepEqual(requestRestart(state, 1001), { ok: true });
  assert.equal(acceptRestart(state), true);
  assert.equal(finishLifecycle(state, 0, null), true);
  assert.equal(state.restartRequired, null);
  assert.equal(state.connected, false);
  assert.equal(acceptRestart(state), false);
});

test("blockRestart сохраняет причину и снимает подтверждение", () => {
  const state = lifecycleState();
  updateLifecycle(state, { busy: false, generating: false, native: true }, 1000);
  requestRestart(state, 1000);
  blockRestart(state, "draft");
  assert.equal(state.restartRequested, false);
  assert.equal(state.restartAccepted, false);
  assert.equal(state.restartBlocked, "draft");
  updateLifecycle(state, { busy: false, generating: false, native: true }, 1001);
  assert.equal(state.restartBlocked, null);
  assert.equal(updateLifecycle(state, { busy: "no", generating: false, native: true }), false);
});

test("native URL принимает только loopback и lowercase random prefix", () => {
  assert.equal(validateNativeUrl(url), url);
  for (const value of [
    url.replace("127.0.0.1", "localhost"),
    url.replace("http:", "https:"),
    url.replace("a".repeat(32), "A".repeat(32)),
    url.replace("a".repeat(32), "short"),
    url + "?x=1",
  ]) assert.equal(validateNativeUrl(value), null);
});

test("supervisor передаёт изолированные DEV data и не дублирует восстановленное окно", t => {
  const directory = mkdtempSync(join(tmpdir(), "studio-native-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const state = lifecycleState();
  const spawns = [];
  const child = new EventEmitter();
  child.kill = () => { child.killed = true; };
  const input = new PassThrough();
  const supervisor = createNativeSupervisor({
    root: directory,
    executable: join(directory, "studio.exe"),
    session: directory,
    url,
    state,
    input,
    output: { log() {}, error() {} },
    spawnProcess: (executable, args, options) => {
      spawns.push({ executable, args, options });
      return child;
    },
    watchPath: () => { throw new Error("watch unavailable"); },
  });
  t.after(() => { supervisor.close(); input.destroy(); });
  supervisor.launch();
  assert.equal(spawns.length, 1);
  assert.deepEqual(spawns[0].args, ["--dev-url", url, "--dev-session", directory]);
  assert.equal(spawns[0].options.env.APPDATA, join(directory, "appdata"));
  assert.equal(spawns[0].options.env.DRM_LLMSTUDIO_DEV_SESSION, directory);
  state.connected = true;
  state.native = true;
  supervisor.launch();
  assert.equal(spawns.length, 1);
  child.emit("error", new Error("missing executable"));
  assert.equal(state.lastExit.signal, "spawn");
  assert.equal(supervisor.child(), null);
});
