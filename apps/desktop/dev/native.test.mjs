import test from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { PassThrough } from "node:stream";
import {
  acceptRestart,
  blockRestart,
  classifyChange,
  completeLaunch,
  createNativeSupervisor,
  finishLifecycle,
  lifecycleState,
  markBuildFailed,
  markBuildStarted,
  markBuildVerified,
  markChanged,
  readySession,
  requestRestart,
  updateLifecycle,
  validateNativeEndpoint,
  writeDevStatus,
  validateNativeUrl,
  checkWindowsReparseProbe,
  checkWindowsReparsePaths,
  rejectSymlinkAncestors,
  secureSession,
} from "./native.mjs";

const url = "http://127.0.0.1:4321/" + "a".repeat(32) + "/";

function fixture(t, behavior = {}) {
  const directory = mkdtempSync(join(tmpdir(), "studio-native-"));
  const session = join(directory, "session");
  const root = join(session, "source");
  const trusted = join(directory, "trusted");
  const stableRoaming = join(directory, "stable-roaming");
  const stableLocal = join(directory, "stable-local");
  mkdirSync(root, { recursive: true });
  mkdirSync(trusted, { recursive: true });
  mkdirSync(stableRoaming, { recursive: true });
  mkdirSync(stableLocal, { recursive: true });
  const executable = join(trusted, "studio.exe");
  writeFileSync(executable, "old-exe");
  writeFileSync(join(trusted, "drm-stdio-local-worker.exe"), "old-worker");
  writeFileSync(join(session, "endpoint.json"), JSON.stringify({ port: 4321, prefix: "/" + "a".repeat(32) + "/" }));
  writeFileSync(join(session, "ready.json"), JSON.stringify({
    project: "drmLLMstudio",
    state: "ready",
    sha: "a".repeat(40),
    origin: "https://github.com/dreamkinRU/drmLLMstudio.git",
    configSha256: "b".repeat(64),
    branch: "develop",
  }));
  const state = lifecycleState();
  const spawns = [];
  const builds = [];
  const input = new PassThrough();
  const errors = [];
  const output = { log() {}, error(message) { errors.push(message); } };
  const supervisor = createNativeSupervisor({
    root,
    executable,
    session,
    url,
    state,
    input,
    output,
    environment: { APPDATA: stableRoaming, LOCALAPPDATA: stableLocal },
    spawnProcess: (executable, args, options) => {
      const child = new EventEmitter();
      child.kill = () => { child.killed = true; };
      spawns.push({ child, executable, args, options });
      if (behavior.autoSpawn !== false) queueMicrotask(() => child.emit("spawn"));
      return child;
    },
    buildProcess: (executable, args, options) => {
      const child = new EventEmitter();
      child.kill = () => { child.killed = true; };
      const attempt = builds.length;
      builds.push({ child, executable, args, options, attempt });
      queueMicrotask(() => {
        behavior.onBuild?.({ attempt, state, options });
        const code = typeof behavior.buildCode === "function" ? behavior.buildCode(attempt) : behavior.buildCode ?? 0;
        if (code === 0 && behavior.writeOutput !== false) {
          const output = join(options.env.CARGO_TARGET_DIR, "debug", process.platform === "win32" ? "drmLLMstudio.exe" : "drmLLMstudio");
          mkdirSync(dirname(output), { recursive: true });
          writeFileSync(output, `new-exe-${attempt}`);
        }
        child.emit("exit", code, null);
      });
      return child;
    },
    watchPath: () => { throw new Error("watch unavailable"); },
  });
  t.after(() => {
    supervisor.close();
    input.destroy();
    rmSync(directory, { recursive: true, force: true });
  });
  return { directory, session, root, trusted, stableRoaming, stableLocal, executable, state, spawns, builds, errors, supervisor };
}

const idle = (state, now = Date.now()) => updateLifecycle(state, { busy: false, generating: false, native: true }, now);

test("Runtime нельзя снять последующим изменением Core или shell", async t => {
  const f = fixture(t);
  for (const path of ["tools/llama-native/worker.rs", "crates/core/lib.rs", "apps/desktop/src-tauri/src/main.rs"]) {
    markChanged(f.state, path);
  }
  assert.equal(f.state.restartRequired, "runtime");
  assert.equal(await f.supervisor.buildNow(), false);
  assert.equal(f.builds.length, 0);
});

test("изменения разделяются на frontend, shell, Core и Runtime", () => {
  assert.equal(classifyChange("apps/desktop/src/StudioApp.tsx"), "frontend");
  assert.equal(classifyChange("packages/visual/skin/SkinStudio.tsx"), "frontend");
  assert.equal(classifyChange("apps/desktop/src-tauri/src/main.rs"), "shell");
  assert.equal(classifyChange("apps/desktop/src-tauri/Cargo.lock"), "shell");
  assert.equal(classifyChange("apps/desktop/launch-trust/Cargo.lock"), "shell");
  assert.equal(classifyChange("crates/drm-composition/src/lib.rs"), "core");
  assert.equal(classifyChange("crates/drm-llm/src/lib.rs"), "runtime");
  assert.equal(classifyChange("tools/llama-native/src/bin/drm-stdio-local-worker.rs"), "runtime");
  assert.equal(classifyChange("Cargo.lock"), "core");
  assert.equal(classifyChange("docs/DEV_LIVE.md"), "none");
  const state = lifecycleState();
  state.restartRequested = true;
  state.restartAccepted = true;
  assert.equal(markChanged(state, "crates/drm-composition/src/lib.rs"), "core");
  assert.equal(state.restartRequired, "core");
  assert.equal(state.revision, 1);
  assert.equal(state.restartRequested, false);
  assert.equal(state.restartAccepted, false);
  assert.equal(markChanged(state, "apps/desktop/src/StudioApp.tsx"), "frontend");
  assert.equal(state.revision, 1);
});

test("restart требует свежего idle native lifecycle и проверенной revision", () => {
  const state = lifecycleState();
  assert.equal(requestRestart(state, 1000).ok, false);
  assert.equal(updateLifecycle(state, { busy: true, generating: true, native: true }, 1000), true);
  assert.equal(requestRestart(state, 1000).ok, false);
  idle(state, 1000);
  assert.equal(requestRestart(state, 6001).ok, false);
  markChanged(state, "crates/drm-composition/src/lib.rs");
  assert.equal(requestRestart(state, 1001).ok, false);
  markBuildStarted(state, state.revision);
  markBuildVerified(state, state.revision);
  idle(state, 1002);
  assert.equal(state.restartRequested, true);
  assert.equal(acceptRestart(state, 1003), true);
  assert.equal(finishLifecycle(state, 0, null), true);
  assert.equal(state.restartRequired, "core");
  assert.equal(completeLaunch(state, state.revision), true);
  assert.equal(state.restartRequired, null);
  assert.equal(state.connected, false);
  assert.equal(acceptRestart(state, 1004), false);
});

test("unexpected exit сохраняет pending revision и не подтверждает relaunch", () => {
  const state = lifecycleState();
  markChanged(state, "apps/desktop/src-tauri/src/main.rs");
  markBuildStarted(state, state.revision);
  markBuildFailed(state, state.revision, "compile failed");
  assert.equal(finishLifecycle(state, 1, null), false);
  assert.equal(state.restartRequired, "shell");
  assert.equal(state.restartPrepared, false);
  assert.equal(state.buildError, "compile failed");
  assert.equal(acceptRestart(state, Date.now()), false);
});

test("blockRestart не создаёт close loop и снимается только ручным request", () => {
  const state = lifecycleState();
  markChanged(state, "crates/drm-composition/src/lib.rs");
  markBuildVerified(state, state.revision);
  idle(state, 1000);
  assert.equal(state.restartRequested, true);
  blockRestart(state, "draft");
  assert.equal(state.restartRequested, false);
  assert.equal(state.restartAccepted, false);
  assert.equal(state.restartBlocked, "draft");
  idle(state, 1001);
  assert.equal(state.restartRequested, false);
  assert.equal(state.restartBlocked, "draft");
  assert.equal(requestRestart(state, 1002, true).ok, false);
  assert.equal(requestRestart(state, 1002).ok, true);
  assert.equal(state.restartBlocked, null);
  assert.equal(updateLifecycle(state, { busy: "no", generating: false, native: true }), false);
});

test("native URL и endpoint привязаны к canonical loopback origin", t => {
  const f = fixture(t);
  assert.equal(validateNativeUrl(url), url);
  assert.equal(validateNativeEndpoint(f.session, url), true);
  for (const value of [
    url.replace("127.0.0.1", "localhost"),
    url.replace("http:", "https:"),
    url.replace("a".repeat(32), "A".repeat(32)),
    url.replace("a".repeat(32), "short"),
    url.replace(":4321", ":04321"),
    url + "?x=1",
  ]) assert.equal(validateNativeUrl(value), null);
  assert.equal(validateNativeEndpoint(f.session, url.replace(":4321", ":4322")), false);
  writeFileSync(join(f.session, "endpoint.json"), JSON.stringify({ port: 4321, prefix: "/" + "b".repeat(32) + "/" }));
  assert.equal(validateNativeEndpoint(f.session, url), false);
});

test("supervisor передаёт изолированные DEV data и не создаёт их до Rust guard", async t => {
  const f = fixture(t);
  f.supervisor.launch();
  await Promise.resolve();
  assert.equal(f.spawns.length, 1);
  assert.deepEqual(f.spawns[0].args, ["--dev-url", url, "--dev-session", f.session]);
  assert.equal(f.spawns[0].options.env.APPDATA, join(f.session, "appdata"));
  assert.equal(f.spawns[0].options.env.LOCALAPPDATA, join(f.session, "local"));
  assert.equal(f.spawns[0].options.env.DRM_LLMSTUDIO_DEV_SESSION, f.session);
  assert.equal(f.spawns[0].options.env.DRM_LLMSTUDIO_STABLE_APPDATA, f.stableRoaming);
  assert.equal(f.spawns[0].options.env.DRM_LLMSTUDIO_STABLE_LOCALAPPDATA, f.stableLocal);
  assert.equal(existsSync(join(f.session, "appdata")), false);
  assert.equal(existsSync(join(f.session, "local")), false);
  f.supervisor.launch();
  assert.equal(f.spawns.length, 1);
  f.state.connected = true;
  f.state.native = true;
  f.supervisor.launch();
  assert.equal(f.spawns.length, 1);
  f.spawns[0].child.emit("error", new Error("missing executable"));
  assert.equal(f.state.lastExit.signal, "spawn");
  assert.equal(f.supervisor.child(), null);
});

test("targeted build проверяет artifact и запускает только его после cooperative close", async t => {
  const f = fixture(t);
  f.supervisor.launch();
  await Promise.resolve();
  idle(f.state);
  markChanged(f.state, "crates/drm-composition/src/lib.rs");
  assert.equal(await f.supervisor.buildNow(), true, f.state.buildError || f.errors.join("\n"));
  assert.equal(f.builds.length, 1);
  assert.deepEqual(f.builds[0].args.slice(0, 2), ["build", "--manifest-path"]);
  assert.ok(f.builds[0].args.includes("--locked"));
  assert.deepEqual(f.builds[0].args.slice(-2), ["--bin", "drmLLMstudio"]);
  assert.ok(!f.builds[0].args.some(value => value.includes("llama-native")));
  assert.equal(f.state.restartPrepared, true);
  assert.equal(f.state.restartRequested, true);
  const verified = f.supervisor.verifiedExecutable();
  assert.ok(verified.includes("revisions"));
  assert.notEqual(verified, f.executable);
  assert.equal(readFileSync(join(dirname(verified), "drm-stdio-local-worker.exe"), "utf8"), "old-worker");
  const artifact = JSON.parse(readFileSync(join(dirname(verified), "artifact.json"), "utf8"));
  assert.equal(artifact.revision, f.state.revision);
  assert.equal(artifact.sourceSha, "a".repeat(40));
  assert.equal(acceptRestart(f.state), true);
  f.spawns[0].child.emit("exit", 0, null);
  assert.equal(f.state.restartRequired, "core");
  assert.equal(f.supervisor.launch(), true);
  await Promise.resolve();
  assert.equal(f.spawns.length, 2);
  assert.equal(f.spawns[1].executable, verified);
  assert.equal(f.state.restartRequired, "core");
  assert.equal(f.supervisor.lastGoodExecutable(), f.executable);
  assert.equal(f.supervisor.verifiedExecutable(), verified);
  idle(f.state);
  assert.equal(f.state.restartRequired, null);
  assert.equal(f.supervisor.lastGoodExecutable(), verified);
  assert.equal(f.supervisor.verifiedExecutable(), null);
  assert.equal(readFileSync(f.executable, "utf8"), "old-exe");
});

test("spawn без native lifecycle не очищает revision и не меняет last-good", async t => {
  const f = fixture(t);
  f.supervisor.launch();
  await Promise.resolve();
  idle(f.state);
  markChanged(f.state, "crates/drm-composition/src/lib.rs");
  assert.equal(await f.supervisor.buildNow(), true);
  const verified = f.supervisor.verifiedExecutable();
  assert.equal(acceptRestart(f.state), true);
  f.spawns[0].child.emit("exit", 0, null);
  assert.equal(f.supervisor.launch(), true);
  await Promise.resolve();
  f.spawns[1].child.emit("exit", 2, null);
  assert.equal(f.state.restartRequired, "core");
  assert.equal(f.state.restartPrepared, true);
  assert.equal(f.supervisor.lastGoodExecutable(), f.executable);
  assert.equal(f.supervisor.verifiedExecutable(), verified);
  assert.equal(f.spawns.length, 2);
});

test("ошибка сборки и unexpected exit не перезапускают устаревший EXE", async t => {
  const f = fixture(t, { buildCode: 1 });
  f.supervisor.launch();
  await Promise.resolve();
  idle(f.state);
  markChanged(f.state, "apps/desktop/src-tauri/src/main.rs");
  assert.equal(await f.supervisor.buildNow(), false);
  assert.match(f.state.buildError, /code=1/);
  assert.equal(f.state.restartPrepared, false);
  f.spawns[0].child.emit("exit", 1, null);
  assert.equal(f.state.restartRequired, "shell");
  assert.equal(f.supervisor.launch(), false);
  assert.equal(f.spawns.length, 1);
  assert.equal(f.supervisor.lastGoodExecutable(), f.executable);
  assert.equal(f.supervisor.verifiedExecutable(), null);
  assert.equal(readFileSync(f.executable, "utf8"), "old-exe");
});

test("изменение source во время build инвалидирует artifact", async t => {
  const f = fixture(t, {
    onBuild: ({ state }) => markChanged(state, "apps/desktop/src-tauri/src/main.rs"),
  });
  f.supervisor.launch();
  await Promise.resolve();
  idle(f.state);
  markChanged(f.state, "crates/drm-composition/src/lib.rs");
  const revision = f.state.revision;
  assert.equal(await f.supervisor.buildNow(), false);
  assert.equal(f.state.revision, revision + 1);
  assert.equal(f.state.restartPrepared, false);
  assert.equal(f.supervisor.verifiedExecutable(), null);
  assert.equal(f.supervisor.lastGoodExecutable(), f.executable);
  f.supervisor.close();
});

test("native build ждёт ready и отклоняет смену trusted SHA во время сборки", async t => {
  let f;
  f = fixture(t, {
    onBuild: () => {
      const path = join(f.session, "ready.json");
      const marker = JSON.parse(readFileSync(path, "utf8"));
      marker.sha = "c".repeat(40);
      writeFileSync(path, JSON.stringify(marker));
    },
  });
  const readyPath = join(f.session, "ready.json");
  const saved = readFileSync(readyPath, "utf8");
  markChanged(f.state, "crates/drm-composition/src/lib.rs");
  rmSync(readyPath);
  assert.equal(await f.supervisor.buildNow(), false);
  assert.equal(f.builds.length, 0);
  writeFileSync(readyPath, saved);
  assert.equal(await f.supervisor.buildNow(), false);
  assert.equal(f.builds.length, 1);
  assert.match(f.state.buildError, /ready SHA changed/);
  assert.equal(f.state.restartPrepared, false);
  assert.equal(f.supervisor.verifiedExecutable(), null);
  assert.equal(f.supervisor.lastGoodExecutable(), f.executable);
});

test("Runtime profile и frontend не запускают неадресную native пересборку", async t => {
  const f = fixture(t);
  markChanged(f.state, "apps/desktop/src/StudioApp.tsx");
  assert.equal(await f.supervisor.buildNow(), false);
  assert.equal(f.builds.length, 0);
  markChanged(f.state, "tools/llama-native/src/bin/drm-stdio-local-worker.rs");
  assert.equal(await f.supervisor.buildNow(), false);
  assert.equal(f.builds.length, 0);
  assert.equal(f.state.restartRequired, "runtime");
  assert.match(f.state.buildError, /Runtime\/Shader/);
  assert.equal(f.state.restartPrepared, false);
});

function contractFixture(t) {
  const directory = mkdtempSync(join(tmpdir(), "studio-contract-"));
  const session = join(directory, "session");
  const sha = "d".repeat(40);
  const source = join(session, "worktrees", sha);
  mkdirSync(source, { recursive: true });
  writeFileSync(join(source, "fixture.txt"), "fixture");
  const marker = {
    project: "drmLLMstudio",
    state: "ready",
    sha,
    origin: "https://github.com/dreamkinRU/drmLLMstudio.git",
    configSha256: "b".repeat(64),
    branch: "develop",
    contract: "dbm-dev-contract-v2",
    sourcePath: `worktrees/${sha}`,
    kind: "frontend",
    changedPaths: ["apps/desktop/src/StudioApp.tsx"],
  };
  writeFileSync(join(session, "ready.json"), JSON.stringify(marker));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  return { directory, session, sha, source, marker };
}

test("contract v2 принимает только canonical worktrees SHA и validates changedPaths", t => {
  const f = contractFixture(t);
  assert.equal(readySession(f.session)?.sourcePath, f.source);
  const path = join(f.session, "ready.json");
  for (const patch of [
    { sourcePath: "source" },
    { sourcePath: `worktrees/${"e".repeat(40)}` },
    { changedPaths: ["../outside"] },
    { changedPaths: ["/absolute"] },
    { kind: "unknown" },
  ]) {
    writeFileSync(path, JSON.stringify({ ...f.marker, ...patch }));
    assert.equal(readySession(f.session), null);
  }
  writeFileSync(path, JSON.stringify(f.marker));
  rmSync(f.source, { recursive: true });
  symlinkSync(f.directory, f.source, "junction");
  assert.equal(readySession(f.session), null);
});

test("running status проверяет digests, containment, atomic readback и monotonic generation", t => {
  const f = contractFixture(t);
  const running = writeDevStatus(f.session, {
    state: "running", kind: "frontend", sourceSha: f.sha, generation: 7,
    bundleSha256: "a".repeat(64), cssSha256: "b".repeat(64),
  });
  assert.equal(running.generation, 7);
  assert.equal(running.readySha, f.sha);
  const pending = writeDevStatus(f.session, {
    state: "pending", kind: "frontend", sourceSha: f.sha, generation: 3, error: "waiting",
  });
  assert.equal(pending.generation, 8);
  assert.equal(JSON.parse(readFileSync(join(f.session, "running.json"), "utf8")).generation, 8);
  const revisions = join(f.session, "revisions");
  mkdirSync(revisions);
  const artifact = join(revisions, "studio.exe");
  writeFileSync(artifact, "verified-exe");
  const artifactSha256 = createHash("sha256").update("verified-exe").digest("hex");
  const native = writeDevStatus(f.session, {
    state: "running", kind: "native", sourceSha: f.sha, generation: 9, revision: 2,
    artifactPath: "revisions/studio.exe", artifactSha256,
  });
  assert.equal(native.artifactSha256, artifactSha256);
  assert.equal(writeDevStatus(f.session, {
    state: "running", kind: "native", sourceSha: f.sha, generation: 10,
    artifactPath: "../outside.exe", artifactSha256,
  }), null);
  assert.equal(writeDevStatus(f.session, {
    state: "running", kind: "native", sourceSha: f.sha, generation: 10,
    artifactPath: "revisions/studio.exe", artifactSha256: "0".repeat(64),
  }), null);
  assert.equal(JSON.parse(readFileSync(join(f.session, "running.json"), "utf8")).generation, 9);
});

test("ошибка running status не очищает native pending и last-good", () => {
  const state = lifecycleState();
  state.revision = 4;
  state.restartRequired = "core";
  state.restartPrepared = true;
  state.launchRevision = 4;
  state.launchExecutable = "/session/revisions/studio.exe";
  state.launchSourceSha = "d".repeat(40);
  state.launchArtifactSha256 = "a".repeat(64);
  state.runningExecutable = "/trusted/studio.exe";
  state.publishRunning = () => false;
  assert.equal(updateLifecycle(state, { busy: false, generating: false, native: true }, 1000), false);
  assert.equal(state.restartRequired, "core");
  assert.equal(state.restartPrepared, true);
  assert.equal(state.runningExecutable, "/trusted/studio.exe");
  assert.equal(state.launchRevision, 4);
});

test("native build использует sourcePath новой ready generation", async t => {
  const f = fixture(t);
  const sha = "e".repeat(40);
  const source = join(f.session, "worktrees", sha);
  mkdirSync(source, { recursive: true });
  writeFileSync(join(source, "fixture.txt"), "new-source");
  const marker = JSON.parse(readFileSync(join(f.session, "ready.json"), "utf8"));
  writeFileSync(join(f.session, "ready.json"), JSON.stringify({
    ...marker, sha, contract: "dbm-dev-contract-v2", sourcePath: `worktrees/${sha}`,
    kind: "native", changedPaths: ["crates/drm-composition/src/lib.rs"],
  }));
  markChanged(f.state, "crates/drm-composition/src/lib.rs");
  assert.equal(await f.supervisor.buildNow(), true, f.state.buildError || f.errors.join("\n"));
  assert.equal(f.builds[0].options.cwd, source);
  assert.ok(f.builds[0].args[2].startsWith(source));
  assert.equal(f.supervisor.lastGoodExecutable(), f.executable);
});

test("stale pending и running status отклоняются, последняя generation сохраняется", t => {
  const f = contractFixture(t);
  const running = writeDevStatus(f.session, {
    state: "running", kind: "frontend", sourceSha: f.sha, generation: 7,
    bundleSha256: "a".repeat(64), cssSha256: "b".repeat(64),
  });
  assert.equal(running.generation, 7);
  const newer = "e".repeat(40);
  mkdirSync(join(f.session, "worktrees", newer), { recursive: true });
  writeFileSync(join(f.session, "ready.json"), JSON.stringify({
    ...f.marker, sha: newer, sourcePath: `worktrees/${newer}`,
  }));
  assert.equal(writeDevStatus(f.session, {
    state: "pending", kind: "native", sourceSha: f.sha, generation: 8, error: "stale",
  }), null);
  assert.equal(writeDevStatus(f.session, {
    state: "running", kind: "frontend", sourceSha: f.sha, generation: 8,
    bundleSha256: "a".repeat(64), cssSha256: "b".repeat(64),
  }), null);
  const record = JSON.parse(readFileSync(join(f.session, "running.json"), "utf8"));
  assert.equal(record.generation, 7);
  assert.equal(record.state, "running");
  assert.equal(record.sourceSha, f.sha);
});

test("Windows DEV reparse probe distinguishes safe paths, real junctions, and execution failures", () => {
  assert.doesNotThrow(() => checkWindowsReparseProbe({ status: 0 }));
  assert.throws(() => checkWindowsReparseProbe({ status: 2 }), /contains a reparse point/);
  assert.throws(() => checkWindowsReparseProbe({ status: 3, stderr: "Access denied" }), /verification failed \(exit=3\): Access denied/);
  assert.throws(() => checkWindowsReparseProbe({ status: null, error: { code: "ENOENT" } }), /verification failed \(ENOENT\)/);
  assert.throws(() => checkWindowsReparseProbe({ status: null, signal: "SIGTERM" }), /verification failed \(signal=SIGTERM\)/);
});
test("DEV path guard accepts ordinary ancestors and rejects a junction", t => {
  const root = mkdtempSync(join(tmpdir(), "studio-guard-"));
  const ordinary = join(root, "regular", "child");
  mkdirSync(ordinary, { recursive: true });
  const junction = join(root, "junction");
  symlinkSync(ordinary, junction, process.platform === "win32" ? "junction" : "dir");
  t.after(() => rmSync(root, { recursive: true, force: true }));
  assert.doesNotThrow(() => rejectSymlinkAncestors(ordinary));
  assert.throws(() => rejectSymlinkAncestors(junction), /symlink or junction|reparse point/);
});

test("Windows batch checks every ancestor and fails closed for probe results", { skip: process.platform !== "win32" }, t => {
  const root = mkdtempSync(join(tmpdir(), "studio-batch-"));
  const clean = join(root, "first", "child");
  mkdirSync(clean, { recursive: true });
  const list = [clean, join(root, "first"), root];
  t.after(() => rmSync(root, { recursive: true, force: true }));
  let calls = 0;
  let received = [];
  const stub = (_exe, args, options) => {
    calls++;
    assert.equal(args[0], "-NoProfile");
    received = JSON.parse(options.env.DRM_DEV_CHECK_PATHS);
    return { status: 0 };
  };
  assert.doesNotThrow(() => checkWindowsReparsePaths(list, stub));
  assert.equal(calls, 1, "all requested paths use one PowerShell process");
  assert.deepEqual(received, list);
  assert.throws(() => checkWindowsReparsePaths(list, () => ({ status: 2 })), /contains a reparse point/);
  assert.throws(() => checkWindowsReparsePaths(list, () => ({ status: 3, stderr: "Access denied" })), /verification failed/);
  assert.throws(() => checkWindowsReparsePaths(list, () => ({ status: null, error: { code: "ENOENT" } })), /verification failed/);
});

test("secureSession accepts ordinary canonical path, rejects junction and fails closed", t => {
  const root = mkdtempSync(join(tmpdir(), "studio-batch-session-"));
  const ordinary = join(root, "safe", "session");
  mkdirSync(ordinary, { recursive: true });
  const junction = join(root, "junction");
  symlinkSync(ordinary, junction, process.platform === "win32" ? "junction" : "dir");
  t.after(() => rmSync(root, { recursive: true, force: true }));
  assert.equal(secureSession(ordinary), ordinary);
  assert.throws(() => secureSession(junction), /symlink or junction|reparse point/);
  assert.throws(() => secureSession(join(root, "absent")), /ENOENT|no such file/);
});
