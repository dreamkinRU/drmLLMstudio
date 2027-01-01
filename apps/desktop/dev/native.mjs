import { spawn } from "node:child_process";
import { existsSync, mkdirSync, watch } from "node:fs";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

export function lifecycleState() {
  return {
    busy: false,
    generating: false,
    native: false,
    connected: false,
    lastLifecycleAt: 0,
    restartRequired: null,
    restartRequested: false,
    restartAccepted: false,
    restartBlocked: null,
    lastExit: null,
  };
}

export function classifyChange(path) {
  const value = String(path).replaceAll("\\", "/");
  if (/(^|\/)crates\//.test(value) || /(^|\/)Cargo\.(toml|lock)$/.test(value) && !value.includes("apps/desktop/src-tauri/")) return "core";
  if (value.includes("apps/desktop/src-tauri/")) return "shell";
  if (value.includes("apps/desktop/src/") || value.includes("packages/visual/")) return "frontend";
  return "none";
}

export function markChanged(state, path) {
  const kind = classifyChange(path);
  if (kind === "core" || kind === "shell") {
    state.restartRequired = kind;
    state.restartRequested = false;
    state.restartAccepted = false;
  }
  return kind;
}

export function updateLifecycle(state, patch, now = Date.now()) {
  if (!patch || typeof patch !== "object") return false;
  if (typeof patch.busy !== "boolean" || typeof patch.generating !== "boolean" || typeof patch.native !== "boolean") return false;
  state.busy = patch.busy;
  state.generating = patch.generating;
  state.native = patch.native;
  state.connected = true;
  state.lastLifecycleAt = now;
  if (!patch.busy && state.restartBlocked) state.restartBlocked = null;
  return true;
}

export function disconnectLifecycle(state) {
  state.connected = false;
  state.native = false;
  state.lastLifecycleAt = 0;
}

export function requestRestart(state, now = Date.now()) {
  if (state.busy || state.generating) return { ok: false, reason: "Дождитесь завершения генерации и очистки черновика" };
  if (!state.connected || !state.native || now - state.lastLifecycleAt > 5000) return { ok: false, reason: "Нативное окно не на связи" };
  state.restartRequested = true;
  state.restartAccepted = false;
  state.restartBlocked = null;
  return { ok: true };
}

export function acceptRestart(state) {
  if (!state.restartRequested || state.busy || state.generating) return false;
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
  state.restartRequired = null;
  state.restartBlocked = null;
  return relaunch;
}

export function validateNativeUrl(value) {
  try {
    const url = new URL(value);
    if (url.protocol !== "http:" || !["127.0.0.1", "[::1]"].includes(url.hostname) || !url.port ||
        url.username || url.password || url.search || url.hash || !/^\/[a-f0-9]{32}\/$/.test(url.pathname)) return null;
    return url.href;
  } catch {
    return null;
  }
}

export function createNativeSupervisor(options) {
  const state = options.state;
  const output = options.output ?? console;
  const spawnProcess = options.spawnProcess ?? spawn;
  const watchPath = options.watchPath ?? watch;
  const root = resolve(options.root);
  const session = resolve(options.session);
  const url = validateNativeUrl(options.url);
  if (!url) throw new Error("DEV URL должен быть loopback-адресом со случайным префиксом");
  mkdirSync(join(session, "appdata"), { recursive: true });
  let child = null;
  let closed = false;
  let launchTimer = null;
  const watchers = [];

  const launch = () => {
    if (closed) return;
    if (launchTimer) {
      clearTimeout(launchTimer);
      launchTimer = null;
    }
    if (state.connected && state.native) {
      output.log("DEV: существующее нативное окно восстановило соединение; повторный запуск не нужен");
      return;
    }
    state.lastExit = null;
    let processChild;
    try {
      processChild = spawnProcess(resolve(options.executable), ["--dev-url", url, "--dev-session", session], {
        env: {
          ...process.env,
          APPDATA: join(session, "appdata"),
          DRM_LLMSTUDIO_DEV_SESSION: session,
        },
        stdio: "inherit",
        windowsHide: false,
      });
    } catch (error) {
      finishLifecycle(state, null, "spawn");
      output.error(`DEV: не удалось запустить Tauri: ${error.message}`);
      return;
    }
    child = processChild;
    processChild.once("exit", (code, signal) => {
      if (child !== processChild) return;
      child = null;
      const relaunch = finishLifecycle(state, code, signal);
      output.log(`DEV: нативный процесс завершён (code=${code ?? "null"}, signal=${signal ?? "null"})`);
      if (relaunch && !closed) setTimeout(launch, 150);
    });
    processChild.once("error", error => {
      if (child !== processChild) return;
      child = null;
      finishLifecycle(state, null, "spawn");
      output.error(`DEV: не удалось запустить Tauri: ${error.message}`);
    });
  };

  const scheduleLaunch = () => {
    if (launchTimer) clearTimeout(launchTimer);
    launchTimer = setTimeout(launch, 1200);
  };

  const request = () => {
    if (!child && state.lastExit) {
      launch();
      return true;
    }
    const result = requestRestart(state);
    if (!result.ok) {
      output.error(`DEV: ${result.reason}`);
      return false;
    }
    output.log("DEV: перезапуск запрошен; окно закроется после проверки состояния");
    return true;
  };

  const targets = [
    join(root, "crates"),
    join(root, "Cargo.toml"),
    join(root, "Cargo.lock"),
    join(root, "apps/desktop/src-tauri/src"),
    join(root, "apps/desktop/src-tauri/capabilities"),
    join(root, "apps/desktop/src-tauri/Cargo.toml"),
    join(root, "apps/desktop/src-tauri/Cargo.lock"),
    join(root, "apps/desktop/src-tauri/tauri.conf.json"),
  ];
  for (const target of targets) {
    if (!existsSync(target)) continue;
    try {
      const watcher = watchPath(target, { recursive: true }, (_event, filename) => {
        const name = String(filename ?? "");
        if (!name || name.startsWith("target/") || name.includes("/target/") || name.startsWith(".git/")) return;
        const kind = markChanged(state, join(target, name));
        if (kind === "core" || kind === "shell") output.log(`DEV: изменён ${kind}; нажмите r для безопасного перезапуска`);
      });
      watchers.push(watcher);
    } catch (error) {
      output.error(`DEV: наблюдение недоступно для ${target}: ${error.message}`);
    }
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
    lines.close();
    for (const watcher of watchers) watcher.close();
    if (child && !state.busy && !state.generating) child.kill();
    else if (child) output.error("DEV: окно не закрыто автоматически во время генерации или ввода; завершите его вручную");
  }

  return { launch, scheduleLaunch, request, close, child: () => child };
}
