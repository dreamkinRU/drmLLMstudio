import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  constants,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  renameSync,
  unlinkSync,
  watch,
  writeFileSync,
} from "node:fs";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { createInterface } from "node:readline";

const nativeKinds = new Set(["core", "shell", "runtime"]);
const workerNames = ["drm-stdio-local-worker.exe", "drm-worker-cpu.exe"];
export const DEV_CONTRACT_V2 = "dbm-dev-contract-v2";
export const DEV_RUNNING_SCHEMA = "dbm-dev-running-v1";

export function lifecycleState() {
  return {
    busy: false,
    generating: false,
    native: false,
    connected: false,
    lastLifecycleAt: 0,
    revision: 0,
    restartRequired: null,
    restartPrepared: false,
    restartRequested: false,
    restartAccepted: false,
    restartBlocked: null,
    buildInProgress: false,
    buildError: null,
    launchRevision: null,
    launchExecutable: null,
    launchSourceSha: null,
    launchArtifactSha256: null,
    runningRevision: null,
    runningExecutable: null,
    runningSourceSha: null,
    runningArtifactSha256: null,
    publishRunning: null,
    lastExit: null,
  };
}

export function classifyChange(path) {
  const value = String(path).replaceAll("\\", "/");
  if (value.includes("tools/llama-native/") || value.includes("crates/drm-llm/")) return "runtime";
  if (/(^|\/)crates\//.test(value)) return "core";
  if (value.includes("apps/desktop/src-tauri/") || value.includes("apps/desktop/launch-trust/")) return "shell";
  if (/(^|\/)Cargo\.(toml|lock)$/.test(value)) return "core";
  if (value.includes("apps/desktop/src/") || value.includes("packages/visual/")) return "frontend";
  return "none";
}

export function markNativeKind(state, kind) {
  if (nativeKinds.has(kind)) {
    state.revision += 1;
    // Runtime/Shader требует отдельного подтверждения даже в смешанной ревизии.
    if (state.restartRequired !== "runtime") state.restartRequired = kind;
    state.restartPrepared = false;
    state.restartRequested = false;
    state.restartAccepted = false;
    state.restartBlocked = null;
    state.buildError = null;
  }
  return kind;
}

export function markChanged(state, path) {
  return markNativeKind(state, classifyChange(path));
}

export function markBuildStarted(state, revision) {
  if (state.revision !== revision || !state.restartRequired) return false;
  state.buildInProgress = true;
  state.buildError = null;
  return true;
}

export function markBuildVerified(state, revision) {
  if (state.revision !== revision || !state.restartRequired) return false;
  state.buildInProgress = false;
  state.buildError = null;
  state.restartPrepared = true;
  return true;
}

export function markBuildFailed(state, revision, message) {
  if (state.revision !== revision) return false;
  state.buildInProgress = false;
  state.restartPrepared = false;
  state.buildError = String(message || "Native build failed").slice(0, 240);
  return true;
}

export function completeLaunch(state, revision) {
  if (state.revision !== revision || !state.restartPrepared) return false;
  state.restartRequired = null;
  state.restartPrepared = false;
  state.buildInProgress = false;
  state.buildError = null;
  return true;
}

export function updateLifecycle(state, patch, now = Date.now()) {
  if (!patch || typeof patch !== "object") return false;
  if (typeof patch.busy !== "boolean" || typeof patch.generating !== "boolean" || typeof patch.native !== "boolean") return false;
  state.busy = patch.busy;
  state.generating = patch.generating;
  state.native = patch.native;
  state.connected = true;
  state.lastLifecycleAt = now;
  if (state.native && state.launchRevision !== null && state.launchRevision === state.revision && state.restartPrepared) {
    if (state.publishRunning) {
      const confirmed = state.publishRunning({
        state: "running",
        kind: "native",
        sourceSha: state.launchSourceSha,
        generation: now,
        revision: state.launchRevision,
        artifactSha256: state.launchArtifactSha256,
      });
      if (!confirmed) return false;
    }
    state.runningRevision = state.launchRevision;
    state.runningExecutable = state.launchExecutable;
    state.runningSourceSha = state.launchSourceSha;
    state.runningArtifactSha256 = state.launchArtifactSha256;
    completeLaunch(state, state.launchRevision);
    state.launchRevision = null;
    state.launchExecutable = null;
    state.launchSourceSha = null;
    state.launchArtifactSha256 = null;
  }
  if (state.restartPrepared && state.restartRequired && !state.restartRequested && !state.restartBlocked) {
    requestRestart(state, now, true);
  }
  return true;
}

export function disconnectLifecycle(state) {
  state.connected = false;
  state.native = false;
  state.lastLifecycleAt = 0;
}

export function requestRestart(state, now = Date.now(), automatic = false) {
  if (automatic && state.restartBlocked) return { ok: false, reason: state.restartBlocked };
  if (state.busy || state.generating) return { ok: false, reason: "Дождитесь завершения генерации и очистки черновика" };
  if (state.restartRequired && !state.restartPrepared) {
    return { ok: false, reason: state.buildError || "Дождитесь проверенной native-сборки" };
  }
  if (!state.connected || !state.native || now - state.lastLifecycleAt > 5000) return { ok: false, reason: "Нативное окно не на связи" };
  state.restartRequested = true;
  state.restartAccepted = false;
  state.restartBlocked = null;
  return { ok: true };
}

export function acceptRestart(state, now = Date.now()) {
  if (!state.restartRequested || state.busy || state.generating || !state.connected || !state.native ||
      now - state.lastLifecycleAt > 5000 || state.restartRequired && !state.restartPrepared) return false;
  state.restartAccepted = true;
  return true;
}

export function blockRestart(state, reason) {
  state.restartRequested = false;
  state.restartAccepted = false;
  state.restartBlocked = String(reason || "Перезапуск отклонён окном").slice(0, 240);
}

export function finishLifecycle(state, code, signal) {
  const relaunch = state.restartAccepted;
  state.lastExit = { code, signal, at: Date.now() };
  state.connected = false;
  state.native = false;
  state.lastLifecycleAt = 0;
  state.restartRequested = false;
  state.restartAccepted = false;
  state.restartBlocked = null;
  state.launchRevision = null;
  state.launchExecutable = null;
  state.launchSourceSha = null;
  state.launchArtifactSha256 = null;
  return relaunch;
}

export function validateNativeUrl(value) {
  try {
    const url = new URL(value);
    if (url.protocol !== "http:" || !["127.0.0.1", "[::1]"].includes(url.hostname) || !url.port ||
        url.username || url.password || url.search || url.hash || !/^\/[a-f0-9]{32}\/$/.test(url.pathname) || value !== url.href) return null;
    return url.href;
  } catch {
    return null;
  }
}

function inside(base, path) {
  const part = relative(base, path);
  return part === "" || part !== ".." && !part.startsWith(".." + sep) && !isAbsolute(part);
}


// Fail closed without confusing an actual reparse point with a PowerShell runtime error.
// Bounded stderr is diagnostic only; it is never used to authorize the session.
export function checkWindowsReparseProbe(result) {
  if (!result.error && result.status === 0) return;
  if (!result.error && result.status === 2) throw new Error("DEV path contains a reparse point");
  const kind = result.error?.code || (result.signal ? `signal=${result.signal}` : `exit=${result.status ?? "null"}`);
  const details = String(result.stderr ?? "").replace(/[\r\n\t]+/g, " ").trim().slice(0, 360);
  throw new Error(`DEV path verification failed (${kind})${details ? ": " + details : ""}`);
}

// All existing requested paths are checked by a single fail-closed
// Windows PowerShell probe. This never caches a path decision.
export function checkWindowsReparsePaths(paths, runProbe = spawnSync) {
  if (process.platform !== "win32" || paths.length === 0) return;
  const command = "$ErrorActionPreference='Stop'; try { $paths = ConvertFrom-Json -InputObject $env:DRM_DEV_CHECK_PATHS; foreach ($path in @($paths)) { $item = Get-Item -LiteralPath $path -Force -ErrorAction Stop; if (($item.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) { exit 2 } }; exit 0 } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 3 }";
  const result = runProbe("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", command], {
    env: { ...process.env, DRM_DEV_CHECK_PATHS: JSON.stringify(paths) },
    encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: 10000, maxBuffer: 8192,
    windowsHide: true,
  });
  checkWindowsReparseProbe(result);
}

function inspectedAncestors(path) {
  const absolute = resolve(path);
  const existing = [];
  for (let current = absolute; ; current = dirname(current)) {
    let metadata;
    try {
      metadata = lstatSync(current);
    } catch (error) {
      if (error.code === "ENOENT") {
        const parent = dirname(current);
        if (parent === current) break;
        continue;
      }
      throw error;
    }
    if (metadata.isSymbolicLink()) throw new Error("DEV path contains a symlink or junction");
    existing.push(current);
    const parent = dirname(current);
    if (parent === current) break;
  }
  return existing;
}

export function rejectSymlinkAncestors(path) {
  // For a standalone call, retain the original one-process fail-closed check.
  checkWindowsReparsePaths(inspectedAncestors(path));
}

export function secureSession(value) {
  if (!isAbsolute(value)) throw new Error("DEV session must be absolute");
  // Both original and canonical ancestors are inspected via lstat, then all
  // existing paths are sent to a single fail-closed Windows reparse probe.
  // Never cache approvals across calls; this is a synchronous-only batch.
  const sourcePaths = inspectedAncestors(value);
  const session = realpathSync(value);
  if (!lstatSync(session).isDirectory()) throw new Error("DEV session is not a directory");
  const canonicalPaths = inspectedAncestors(session);
  checkWindowsReparsePaths([...new Set([...sourcePaths, ...canonicalPaths])]);
  return session;
}

export function readySession(session) {
  try {
    const canonical = secureSession(session);
    const file = join(canonical, "ready.json");
    rejectSymlinkAncestors(file);
    const fileMetadata = lstatSync(file);
    if (!fileMetadata.isFile() || fileMetadata.isSymbolicLink() || fileMetadata.size > 16384) return null;
    const marker = JSON.parse(readFileSync(file, "utf8"));
    if (marker.project !== "drmLLMstudio" || marker.state !== "ready" ||
        typeof marker.sha !== "string" || !/^[a-f0-9]{40}$/.test(marker.sha) ||
        marker.origin !== "https://github.com/dreamkinRU/drmLLMstudio.git" ||
        typeof marker.configSha256 !== "string" || !/^[a-f0-9]{64}$/.test(marker.configSha256) ||
        typeof marker.branch !== "string" || !/^(develop|feature\/[A-Za-z0-9][A-Za-z0-9_./-]*)$/.test(marker.branch) ||
        marker.branch.includes("..") || marker.branch.split("/").some(part =>
          !part || part.startsWith(".") || part.endsWith(".") || part.endsWith(".lock"))) return null;
    const contract = marker.contract ?? null;
    if (contract !== null && contract !== DEV_CONTRACT_V2) return null;
    let source = join(canonical, "source"), kind = "frontend", changedPaths = [];
    if (contract === DEV_CONTRACT_V2) {
      if (marker.sourcePath !== `worktrees/${marker.sha}` || !["frontend", "native", "runtime", "metadata"].includes(marker.kind) ||
          !Array.isArray(marker.changedPaths) || marker.changedPaths.length > 50) return null;
      for (const path of marker.changedPaths) {
        if (typeof path !== "string" || !path || path.length > 240 || isAbsolute(path) || path.includes("\\") ||
            path.split("/").some(part => !part || part === "." || part === "..")) return null;
      }
      source = join(canonical, marker.sourcePath);
      kind = marker.kind;
      changedPaths = [...marker.changedPaths];
    }
    rejectSymlinkAncestors(source);
    const sourceMetadata = lstatSync(source);
    const canonicalSource = realpathSync(source);
    const expected = contract === DEV_CONTRACT_V2 ? join(canonical, "worktrees", marker.sha) : join(canonical, "source");
    if (!sourceMetadata.isDirectory() || sourceMetadata.isSymbolicLink() || canonicalSource !== expected ||
        contract === DEV_CONTRACT_V2 && dirname(canonicalSource) !== join(canonical, "worktrees")) return null;
    return { sha: marker.sha, branch: marker.branch, config: marker.configSha256, contract, sourcePath: canonicalSource, kind, changedPaths };
  } catch {
    return null;
  }
}

export function writeDevStatus(session, value) {
  let temporary = null;
  try {
    const canonical = secureSession(session);
    const ready = readySession(canonical);
    if (!ready || ready.contract !== DEV_CONTRACT_V2 || !value || !["running", "pending"].includes(value.state) ||
        !["frontend", "native"].includes(value.kind) || typeof value.sourceSha !== "string" ||
        !/^[a-f0-9]{40}$/.test(value.sourceSha) || ready.sha !== value.sourceSha ||
        value.revision !== undefined && (!Number.isInteger(value.revision) || value.revision < 0)) return null;
    const path = join(canonical, "running.json");
    rejectSymlinkAncestors(path);
    let previousGeneration = 0;
    if (existsSync(path)) {
      const metadata = lstatSync(path);
      if (!metadata.isFile() || metadata.isSymbolicLink() || metadata.size > 16384) return null;
      const previous = JSON.parse(readFileSync(path, "utf8"));
      if (!Number.isInteger(previous.generation) || previous.generation < 0) return null;
      previousGeneration = previous.generation;
    }
    const requested = Number.isInteger(value.generation) && value.generation > 0 ? value.generation : Date.now();
    const generation = Math.max(requested, previousGeneration + 1, 1);
    const record = {
      schema: DEV_RUNNING_SCHEMA,
      contract: DEV_CONTRACT_V2,
      project: "drmLLMstudio",
      state: value.state,
      kind: value.kind,
      sourceSha: value.sourceSha,
      readySha: ready.sha,
      generation,
      revision: value.revision ?? 0,
    };
    if (value.state === "running" && value.kind === "frontend") {
      if (typeof value.bundleSha256 !== "string" || !/^[a-f0-9]{64}$/.test(value.bundleSha256) ||
          typeof value.cssSha256 !== "string" || !/^[a-f0-9]{64}$/.test(value.cssSha256)) return null;
      record.bundleSha256 = value.bundleSha256;
      record.cssSha256 = value.cssSha256;
    }
    if (value.state === "running" && value.kind === "native") {
      if (typeof value.artifactPath !== "string" || !value.artifactPath || isAbsolute(value.artifactPath) ||
          value.artifactPath.split(/[\\/]/).some(part => !part || part === "." || part === "..") ||
          typeof value.artifactSha256 !== "string" || !/^[a-f0-9]{64}$/.test(value.artifactSha256)) return null;
      const artifact = join(canonical, value.artifactPath);
      rejectSymlinkAncestors(artifact);
      if (!inside(canonical, artifact) || artifact === canonical || realpathSync(artifact) !== artifact ||
          !lstatSync(artifact).isFile() || lstatSync(artifact).isSymbolicLink() ||
          createHash("sha256").update(readFileSync(artifact)).digest("hex") !== value.artifactSha256) return null;
      record.artifactPath = value.artifactPath;
      record.artifactSha256 = value.artifactSha256;
    }
    if (value.state === "pending") record.error = String(value.error || "DEV revision pending").slice(0, 240);
    temporary = join(canonical, `running.${process.pid}.${generation}.tmp`);
    writeFileSync(temporary, JSON.stringify(record), { mode: 0o600, flag: "wx" });
    renameSync(temporary, path);
    temporary = null;
    return record;
  } catch {
    if (temporary) {
      try { unlinkSync(temporary); } catch {}
    }
    return null;
  }
}

function sessionDirectory(session, names) {
  let current = secureSession(session);
  for (const name of names) {
    if (!name || name === "." || name === ".." || name.includes("/") || name.includes("\\")) {
      throw new Error("Invalid DEV directory component");
    }
    const next = join(current, name);
    rejectSymlinkAncestors(next);
    mkdirSync(next, { recursive: true });
    const canonical = realpathSync(next);
    if (!lstatSync(canonical).isDirectory() || dirname(canonical) !== current || !inside(current, canonical)) {
      throw new Error("DEV directory escapes the session");
    }
    rejectSymlinkAncestors(canonical);
    current = canonical;
  }
  return current;
}

export function validateNativeEndpoint(session, value) {
  try {
    const url = new URL(validateNativeUrl(value));
    const path = join(secureSession(session), "endpoint.json");
    const metadata = lstatSync(path);
    if (!metadata.isFile() || metadata.isSymbolicLink() || metadata.size > 256) return false;
    const saved = JSON.parse(readFileSync(path, "utf8"));
    return Object.keys(saved).sort().join(",") === "port,prefix" &&
      Number.isInteger(saved.port) && String(saved.port) === url.port && saved.prefix === url.pathname;
  } catch {
    return false;
  }
}

function nativeTargets(root) {
  return [
    join(root, "crates"),
    join(root, "Cargo.toml"),
    join(root, "Cargo.lock"),
    join(root, "tools/llama-native/src"),
    join(root, "tools/llama-native/Cargo.toml"),
    join(root, "tools/llama-native/Cargo.lock"),
    join(root, "apps/desktop/src-tauri/src"),
    join(root, "apps/desktop/src-tauri/capabilities"),
    join(root, "apps/desktop/src-tauri/Cargo.toml"),
    join(root, "apps/desktop/src-tauri/Cargo.lock"),
    join(root, "apps/desktop/src-tauri/tauri.conf.json"),
    join(root, "apps/desktop/src-tauri/build.rs"),
    join(root, "apps/desktop/launch-trust"),
  ];
}

function fingerprintNative(root) {
  const hash = createHash("sha256");
  const visit = path => {
    if (!existsSync(path)) return;
    const metadata = lstatSync(path);
    if (metadata.isSymbolicLink()) throw new Error("Native source contains a symlink");
    const name = relative(root, path).replaceAll("\\", "/");
    if (metadata.isDirectory()) {
      hash.update(`dir\0${name}\0`);
      for (const entry of readdirSync(path).sort()) {
        if (entry !== "target" && entry !== ".git" && entry !== "gen") visit(join(path, entry));
      }
    } else if (metadata.isFile()) {
      hash.update(`file\0${name}\0`);
      hash.update(readFileSync(path));
      hash.update("\0");
    } else {
      throw new Error("Native source contains a non-regular file");
    }
  };
  for (const target of nativeTargets(root)) visit(target);
  return hash.digest("hex");
}

function runProcess(spawnProcess, executable, args, options, register) {
  return new Promise((resolvePromise, reject) => {
    let settled = false;
    let child;
    const done = (error, code, signal) => {
      if (settled) return;
      settled = true;
      register(null);
      if (error) reject(error);
      else if (code === 0) resolvePromise();
      else reject(new Error(`Native build exited code=${code ?? "null"} signal=${signal ?? "null"}`));
    };
    try {
      child = spawnProcess(executable, args, options);
      register(child);
      child.once("error", error => done(error));
      child.once("exit", (code, signal) => done(null, code, signal));
    } catch (error) {
      done(error);
    }
  });
}

function stageArtifact(session, executable, workerSource, fingerprint, revision, sourceSha) {
  const revisions = sessionDirectory(session, ["revisions"]);
  const directory = mkdtempSync(join(revisions, "build-"));
  const staged = join(directory, executable.includes(".exe") ? "drmLLMstudio.exe" : "drmLLMstudio");
  copyFileSync(executable, staged, constants.COPYFILE_EXCL);
  const digest = path => createHash("sha256").update(readFileSync(path)).digest("hex");
  const sha256 = digest(executable);
  if (!sha256 || digest(staged) !== sha256) throw new Error("Staged executable hash mismatch");
  for (const name of workerNames) {
    const worker = join(workerSource, name);
    if (existsSync(worker)) {
      rejectSymlinkAncestors(worker);
      if (!lstatSync(worker).isFile() || lstatSync(worker).isSymbolicLink()) throw new Error("DEV worker is not a regular file");
      copyFileSync(worker, join(directory, name), constants.COPYFILE_EXCL);
    }
  }
  writeFileSync(join(directory, "artifact.json"), JSON.stringify({ revision, sourceSha, fingerprint, sha256 }), { flag: "wx" });
  return { path: staged, sha256 };
}

export function createNativeSupervisor(options) {
  const state = options.state;
  const output = options.output ?? console;
  const spawnProcess = options.spawnProcess ?? spawn;
  const buildProcess = options.buildProcess ?? spawn;
  const watchPath = options.watchPath ?? watch;
  const environment = options.environment ?? process.env;
  const session = secureSession(options.session);
  const root = realpathSync(resolve(options.root));
  rejectSymlinkAncestors(root);
  if (!inside(session, root)) throw new Error("DEV source escapes the session");
  const initialReady = readySession(session);
  if (initialReady?.contract === DEV_CONTRACT_V2) {
    state.publishRunning = value => writeDevStatus(session, {
      ...value,
      artifactPath: value.state === "running" && value.kind === "native" ? relative(session, state.launchExecutable) : value.artifactPath,
    }) !== null;
  }
  const url = validateNativeUrl(options.url);
  if (!url || !validateNativeEndpoint(session, url)) throw new Error("DEV endpoint.json does not bind the exact URL");
  let lastGoodExecutable = realpathSync(resolve(options.executable));
  if (!lstatSync(lastGoodExecutable).isFile()) throw new Error("DEV executable is not a file");
  let verifiedExecutable = null;
  let verifiedRevision = null;
  let verifiedSourceSha = null;
  let verifiedArtifactSha256 = null;
  let child = null;
  let buildChild = null;
  let closed = false;
  let building = false;
  let buildAgain = false;
  let launchTimer = null;
  let buildTimer = null;
  const watchers = [];

  const reconcileLaunch = () => {
    if (!state.runningExecutable) return;
    lastGoodExecutable = state.runningExecutable;
    if (verifiedExecutable === state.runningExecutable && verifiedRevision === state.runningRevision) {
      verifiedExecutable = null;
      verifiedRevision = null;
      verifiedSourceSha = null;
      verifiedArtifactSha256 = null;
    }
    state.runningRevision = null;
    state.runningExecutable = null;
    state.runningSourceSha = null;
    state.runningArtifactSha256 = null;
  };

  const launch = () => {
    if (closed) return false;
    reconcileLaunch();
    if (state.lastExit && state.restartRequired && (!state.restartPrepared || !verifiedExecutable)) {
      output.error("DEV: устаревший EXE не перезапущен; нужна проверенная сборка");
      return false;
    }
    if (launchTimer) {
      clearTimeout(launchTimer);
      launchTimer = null;
    }
    if (state.connected && state.native) {
      output.log("DEV: существующее нативное окно восстановило соединение; повторный запуск не нужен");
      return false;
    }
    if (child) {
      output.log("DEV: native process уже запущен; ожидаем lifecycle");
      return false;
    }
    let executable = lastGoodExecutable;
    let revision = null;
    if (verifiedExecutable && state.restartPrepared) {
      executable = verifiedExecutable;
      revision = verifiedRevision;
    }
    state.lastExit = null;
    state.launchRevision = revision;
    state.launchExecutable = revision === null ? null : executable;
    state.launchSourceSha = revision === null ? null : verifiedSourceSha;
    state.launchArtifactSha256 = revision === null ? null : verifiedArtifactSha256;
    let processChild;
    try {
      processChild = spawnProcess(executable, ["--dev-url", url, "--dev-session", session], {
        env: {
          ...environment,
          APPDATA: join(session, "appdata"),
          LOCALAPPDATA: join(session, "local"),
          DRM_LLMSTUDIO_DEV_SESSION: session,
          DRM_LLMSTUDIO_STABLE_APPDATA: environment.APPDATA ?? "",
          DRM_LLMSTUDIO_STABLE_LOCALAPPDATA: environment.LOCALAPPDATA ?? "",
        },
        stdio: "inherit",
        windowsHide: false,
      });
    } catch (error) {
      finishLifecycle(state, null, "spawn");
      output.error(`DEV: не удалось запустить Tauri: ${error.message}`);
      return false;
    }
    child = processChild;
    processChild.once("spawn", () => {
      if (child !== processChild) return;
      if (revision !== null) output.log("DEV: новый EXE spawned; revision ждёт native lifecycle");
    });
    processChild.once("exit", (code, signal) => {
      if (child !== processChild) return;
      child = null;
      reconcileLaunch();
      const relaunch = finishLifecycle(state, code, signal);
      output.log(`DEV: нативный процесс завершён (code=${code ?? "null"}, signal=${signal ?? "null"})`);
      if (relaunch && !closed) setTimeout(launch, 150);
    });
    processChild.once("error", error => {
      if (child !== processChild) return;
      child = null;
      reconcileLaunch();
      finishLifecycle(state, null, "spawn");
      output.error(`DEV: не удалось запустить Tauri: ${error.message}`);
    });
    return true;
  };

  const scheduleLaunch = () => {
    if (launchTimer) clearTimeout(launchTimer);
    launchTimer = setTimeout(launch, 1200);
  };

  const scheduleBuild = () => {
    if (buildTimer) clearTimeout(buildTimer);
    buildTimer = setTimeout(() => {
      buildTimer = null;
      void buildNow();
    }, 250);
  };

  const buildNow = async () => {
    if (closed || !state.restartRequired) return false;
    reconcileLaunch();
    if (building) {
      buildAgain = true;
      return false;
    }
    const revision = state.revision;
    const readyBefore = readySession(session);
    if (!readyBefore) {
      output.log("DEV: native build ожидает ready.json с trusted SHA");
      return false;
    }
    if (state.restartRequired === "runtime") {
      const message = "Runtime/Shader profile requires a separately verified trusted build; last good EXE retained";
      markBuildFailed(state, revision, message);
      output.error(`DEV: ${message}`);
      return false;
    }
    building = true;
    buildAgain = false;
    let restartReady = false;
    markBuildStarted(state, revision);
    if (initialReady?.contract === DEV_CONTRACT_V2) {
      writeDevStatus(session, { state: "pending", kind: "native", sourceSha: readyBefore.sha, revision, error: "Native build started" });
    }
    try {
      const buildRoot = readyBefore.sourcePath;
      const before = fingerprintNative(buildRoot);
      const target = sessionDirectory(session, ["cache", "cargo-target"]);
      const manifest = join(buildRoot, "apps/desktop/src-tauri/Cargo.toml");
      await runProcess(buildProcess, options.cargo ?? "cargo", [
        "build", "--manifest-path", manifest, "--locked", "--bin", "drmLLMstudio",
      ], {
        cwd: buildRoot,
        env: { ...environment, CARGO_TARGET_DIR: target },
        stdio: "inherit",
        windowsHide: true,
      }, value => { buildChild = value; });
      const after = fingerprintNative(buildRoot);
      const readyAfter = readySession(session);
      if (before !== after || revision !== state.revision || !readyAfter ||
          readyAfter.sha !== readyBefore.sha || readyAfter.branch !== readyBefore.branch || readyAfter.config !== readyBefore.config ||
          readyAfter.sourcePath !== readyBefore.sourcePath) {
        throw new Error("Native sources or ready SHA changed during build; artifact rejected");
      }
      const executable = join(target, "debug", process.platform === "win32" ? "drmLLMstudio.exe" : "drmLLMstudio");
      if (!existsSync(executable) || !lstatSync(executable).isFile()) throw new Error("Native build output is missing");
      const artifact = stageArtifact(session, executable, dirname(lastGoodExecutable), after, revision, readyBefore.sha);
      if (revision !== state.revision) throw new Error("Native revision changed during staging; artifact rejected");
      verifiedExecutable = artifact.path;
      verifiedRevision = revision;
      verifiedSourceSha = readyBefore.sha;
      verifiedArtifactSha256 = artifact.sha256;
      if (!markBuildVerified(state, revision)) throw new Error("Native revision is no longer current");
      output.log(`DEV: native artifact verified sha256=${artifact.sha256.slice(0, 16)}; waiting for safe restart`);
      restartReady = true;
      return true;
    } catch (error) {
      markBuildFailed(state, revision, error.message);
      if (initialReady?.contract === DEV_CONTRACT_V2) {
        writeDevStatus(session, { state: "pending", kind: "native", sourceSha: readyBefore.sha, revision, error: error.message });
      }
      output.error(`DEV: native build failed; last good EXE retained: ${error.message}`);
      return false;
    } finally {
      const retry = buildAgain || revision !== state.revision && state.restartRequired && !state.buildError;
      building = false;
      buildAgain = false;
      if (restartReady && !closed) request();
      else if (retry && !closed) scheduleBuild();
    }
  };

  const request = () => {
    reconcileLaunch();
    if (building) {
      output.log("DEV: native build уже выполняется; restart останется pending");
      return false;
    }
    if (state.restartRequired && !state.restartPrepared) {
      void buildNow();
      return true;
    }
    if (!child && state.lastExit) return launch();
    const result = requestRestart(state);
    if (!result.ok) {
      output.error(`DEV: ${result.reason}`);
      return false;
    }
    output.log("DEV: перезапуск запрошен; окно закроется после проверки состояния");
    return true;
  };

  for (const target of initialReady?.contract === DEV_CONTRACT_V2 ? [] : nativeTargets(root)) {
    if (!existsSync(target)) continue;
    try {
      const directory = lstatSync(target).isDirectory();
      const watcher = watchPath(target, { recursive: true }, (_event, filename) => {
        const name = String(filename ?? "").replaceAll("\\", "/");
        if (!name || name.startsWith("target/") || name.includes("/target/") || name.startsWith(".git/")) return;
        const kind = markChanged(state, directory ? join(target, name) : target);
        if (nativeKinds.has(kind)) {
          output.log(`DEV: изменён ${kind}; targeted build поставлен в очередь`);
          scheduleBuild();
        }
      });
      watchers.push(watcher);
    } catch (error) {
      output.error(`DEV: наблюдение недоступно для ${target}: ${error.message}`);
    }
  }

  const readyPath = join(session, "ready.json");
  let observedReady = initialReady;
  const acceptReady = () => {
    if (closed) return;
    const next = readySession(session);
    if (!next || next.sha === observedReady?.sha) return;
    if (initialReady && (next.branch !== initialReady.branch || next.config !== initialReady.config ||
        next.contract !== initialReady.contract)) return;
    observedReady = next;
    if (next.contract === DEV_CONTRACT_V2) {
      let marked = false;
      for (const path of next.changedPaths) marked = nativeKinds.has(markChanged(state, path)) || marked;
      if (!marked && next.kind === "native") markNativeKind(state, "core");
      if (next.kind === "runtime") markNativeKind(state, "runtime");
    }
    if (state.restartRequired) scheduleBuild();
  };
  if (existsSync(readyPath)) {
    try {
      // Замена ready.json через rename меняет inode. Наблюдаем каталог.
      const watcher = watchPath(session, { recursive: false }, (_event, file) => {
        if (!file || String(file) === "ready.json") acceptReady();
      });
      watchers.push(watcher);
    } catch (error) {
      output.error(`DEV: наблюдение ready.json недоступно: ${error.message}`);
    }
  }
  if (observedReady?.contract === DEV_CONTRACT_V2 && ["native", "runtime"].includes(observedReady.kind)) {
    markNativeKind(state, observedReady.kind === "runtime" ? "runtime" : "core");
    scheduleBuild();
  }

  const input = options.input ?? process.stdin;
  const lines = createInterface({ input });
  lines.on("line", line => {
    const command = line.trim().toLowerCase();
    if (command === "r") request();
    if (command === "q") close();
  });

  function close() {
    if (closed) return;
    closed = true;
    if (launchTimer) clearTimeout(launchTimer);
    if (buildTimer) clearTimeout(buildTimer);
    lines.close();
    for (const watcher of watchers) watcher.close();
    if (buildChild) buildChild.kill();
    if (child && !state.busy && !state.generating) child.kill();
    else if (child) output.error("DEV: окно не закрыто автоматически во время генерации или ввода; завершите его вручную");
  }

  return {
    launch,
    scheduleLaunch,
    request,
    buildNow,
    acceptReady,
    close,
    child: () => child,
    verifiedExecutable: () => { reconcileLaunch(); return verifiedExecutable; },
    lastGoodExecutable: () => { reconcileLaunch(); return lastGoodExecutable; },
  };
}
