import { createHash, randomBytes } from "node:crypto";
import { existsSync, lstatSync, readFileSync, realpathSync, renameSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { performance } from "node:perf_hooks";
import { fileURLToPath, pathToFileURL } from "node:url";
import { build, context } from "esbuild";
import {
  DEV_CONTRACT_V2,
  acceptRestart,
  blockRestart,
  createNativeSupervisor,
  disconnectLifecycle,
  lifecycleState,
  readySession,
  rejectSymlinkAncestors,
  secureSession,
  updateLifecycle,
  writeDevStatus,
} from "./native.mjs";

export const DBM_DEV_CONTRACT = "dbm-dev-contract-v2";
const dev = dirname(fileURLToPath(import.meta.url));
const root = resolve(dev, "../../..");
const dependencies = join(root, "apps/desktop/node_modules");
const client = readFileSync(join(dev, "client.js"));
const clientCore = readFileSync(join(dev, "client-core.mjs"));
const hash = (...files) => files.reduce((h, file) => h.update(file), createHash("sha256")).digest("hex");

export function ready(session) {
  return readySession(session);
}

export function readVersion(sourcePath) {
  const candidates = [
    [join(sourcePath, "apps/desktop/src-tauri/tauri.conf.json"), text => {
      try {
        const value = JSON.parse(text);
        return typeof value.version === "string" && value.version.length <= 64 ? value.version : null;
      } catch {
        return null;
      }
    }],
    [join(sourcePath, "apps/desktop/package.json"), text => {
      try {
        const value = JSON.parse(text);
        return typeof value.version === "string" && value.version.length <= 64 ? value.version : null;
      } catch {
        return null;
      }
    }],
    [join(sourcePath, "apps/desktop/src-tauri/Cargo.toml"), text => {
      const match = /\[package\][\s\S]*?^version\s*=\s*"([^"\r\n]{1,64})"/m.exec(text);
      return match ? match[1] : null;
    }],
  ];
  for (const [path, parse] of candidates) {
    try {
      const metadata = lstatSync(path);
      if (!metadata.isFile() || metadata.isSymbolicLink() || metadata.size > 65536) continue;
      const version = parse(readFileSync(path, "utf8"));
      if (version) return version;
    } catch {
      continue;
    }
  }
  return null;
}

function inside(base, path) {
  const part = relative(base, path);
  return part !== ".." && !part.startsWith(".." + sep) && !isAbsolute(part);
}

export function options(source, mode = "browser", trace = null) {
  const native = mode === "native";
  const devSource = join(source, "apps/desktop/dev");
  const allowed = [source, dependencies, devSource, join(source, "packages/visual")].map(path => realpathSync(path));
  return {
    absWorkingDir: source,
    outdir: ".dev-memory",
    write: false,
    entryPoints: {
      app: "apps/desktop/dev/main.tsx",
      "render-worker": "packages/visual/plugins/drmrender/src/render-worker.ts",
    },
    format: "esm",
    platform: "browser",
    target: "es2022",
    bundle: true,
    nodePaths: [dependencies],
    loader: { ".drmskin": "text" },
    define: { "process.env.NODE_ENV": JSON.stringify("development") },
    plugins: [{
      name: "dev-browser",
      setup(api) {
        api.onResolve({ filter: /(^|\/)adapters\/native-services$/ }, args => {
          if (relative(realpathSync(devSource), realpathSync(args.importer)) !== "main.tsx") return null;
          return { path: join(devSource, native ? "native-services.ts" : "fixture.ts") };
        });
        if (!native) {
          api.onResolve({ filter: /^@tauri-apps\/api\/(core|window)$/ }, () => ({ path: join(devSource, "fixture.ts") }));
          api.onResolve({ filter: /^@tauri-apps\// }, () => ({ errors: [{ text: "IPC отключён в браузерном DEV" }] }));
        }
        // Resolve package imports from the trusted installation, not worktree ancestors.
        api.onResolve({ filter: /^(react|react-dom|scheduler|@tauri-apps\/api)(\/|$)/ }, async args => {
          if (args.pluginData?.trustedDevResolution) return null;
          const tick = trace ? performance.now() : 0;
          try {
            const result = await api.resolve(args.path, {
              kind: args.kind,
              resolveDir: dirname(dependencies),
              pluginData: { trustedDevResolution: true },
            });
            if (result.errors.length) return { errors: result.errors };
            if (result.external || !result.path || !inside(realpathSync(dependencies), realpathSync(result.path))) {
              return { errors: [{ text: "Импорт вне доверенных зависимостей DEV: " + args.path }] };
            }
            return { path: result.path, namespace: result.namespace, warnings: result.warnings };
          } finally {
            if (trace) {
              trace.packageResolves++;
              trace.packageResolveMs += performance.now() - tick;
            }
          }
        });
        api.onLoad({ filter: /.*/, namespace: "file" }, ({ path }) => {
          const tick = trace ? performance.now() : 0;
          try {
            const actual = realpathSync(path);
            if (!allowed.some(base => inside(base, actual))) throw new Error("Импорт вне источников DEV");
          } finally {
            if (trace) {
              trace.fileChecks++;
              trace.pathCheckMs += performance.now() - tick;
            }
          }
        });
      },
    }],
  };
}

export async function buildAddressed(source, mode = "browser", onTrace = () => {}, includeMetafile = false) {
  const started = performance.now();
  const trace = { fileChecks: 0, pathCheckMs: 0, packageResolves: 0, packageResolveMs: 0 };
  let preparedAt = started;
  let success = false;
  try {
    const config = options(source, mode, trace);
    if (includeMetafile) config.metafile = true;
    preparedAt = performance.now();
    const result = await build(config);
    success = true;
    return result;
  } finally {
    const ended = performance.now();
    // Counters describe synchronous security checks and package-resolution time
    // inside esbuildMs; they must never bypass canonical path verification.
    onTrace({
      mode, success,
      optionsMs: Math.round(preparedAt - started),
      esbuildMs: Math.round(ended - preparedAt),
      fileChecks: trace.fileChecks,
      pathCheckMs: Math.round(trace.pathCheckMs),
      packageResolves: trace.packageResolves,
      packageResolveMs: Math.round(trace.packageResolveMs),
    });
  }
}

export function store() {
  const generations = [];
  const measurements = [];
  const lifecycle = lifecycleState();
  let status = {};
  return {
    lifecycle,
    status: () => ({
      ...status,
      restartRequired: lifecycle.restartRequired,
      restartPrepared: lifecycle.restartPrepared,
      restartRequested: lifecycle.restartRequested,
      restartBlocked: lifecycle.restartBlocked,
      buildInProgress: lifecycle.buildInProgress,
      buildError: lifecycle.buildError,
      revision: lifecycle.revision,
      lastLatencyMs: measurements.at(-1)?.latencyMs ?? null,
    }),
    metrics: () => measurements.map(item => ({ ...item })),
    get: path => generations[0]?.get(path) ?? generations[1]?.get(path),
    fail() { status = { ...status, error: true }; },
    mismatch(info) { status = { ...status, mismatch: info }; },
    clearMismatch() {
      if (!status.mismatch) return;
      const next = { ...status };
      delete next.mismatch;
      status = next;
    },
    publish(files, source, timing = {}, identity = {}) {
      const { "app.js": app, "app.css": style, "render-worker.js": worker } =
        Object.fromEntries(files.map(file => [basename(file.path), file.contents]));
      if (!app || !style || !worker) throw new Error("Неполный DEV bundle");
      const code = hash(app, worker), css = hash(style);
      generations.unshift(new Map([
        [code + "/app.js", app],
        [code + "/render-worker.js", worker],
        [css + "/app.css", style],
      ]));
      generations.length = 2;
      const now = Date.now();
      const sourceAt = Number.isFinite(timing.sourceAt) ? timing.sourceAt : now;
      const buildMs = Number.isFinite(timing.buildMs) ? Math.max(0, Math.round(timing.buildMs)) : 0;
      status = {
        code,
        css,
        source,
        sourceAt,
        buildMs,
        branch: typeof identity.branch === "string" ? identity.branch : "",
        sha: typeof identity.sha === "string" && /^[a-f0-9]{40}$/.test(identity.sha) ? identity.sha : "",
        version: typeof identity.version === "string" ? identity.version : "",
      };
      console.log(`DEV ${source} build=${buildMs}ms`);
    },
    metric(entry) {
      const item = {
        kind: entry.kind === "css" ? "css" : "component",
        source: String(entry.source ?? "").slice(0, 200),
        latencyMs: Math.round(entry.latencyMs),
        buildMs: Math.max(0, Math.round(entry.buildMs ?? 0)),
        at: Date.now(),
      };
      measurements.push(item);
      measurements.splice(0, Math.max(0, measurements.length - 20));
      console.log(`DEV_LATENCY kind=${item.kind} latency=${item.latencyMs}ms build=${item.buildMs}ms source=${item.source}`);
    },
  };
}

export function follow(session, bundles, compile, mode = "browser", onReady = () => {}) {
  let last, pinned, lastMarker;
  return async function check() {
    // Дешёвая проверка в простое. Чтение новой ревизии по-прежнему требует всех reparse guards.
    let marker;
    try {
      const stat = lstatSync(join(session, "ready.json"), { bigint: true });
      marker = [stat.dev, stat.ino, stat.ctimeNs, stat.mtimeNs, stat.size].join(":");
      if (marker === lastMarker) return;
    } catch { return; }
    const before = ready(session);
    if (!before) return;
    pinned ??= before;
    if (pinned.branch !== before.branch || pinned.config !== before.config || pinned.contract !== before.contract) {
      bundles.mismatch?.({
        branch: before.branch,
        pinnedBranch: pinned.branch,
        configChanged: pinned.config !== before.config,
        contract: before.contract ?? null,
        pinnedContract: pinned.contract ?? null,
      });
      lastMarker = marker;
      return;
    }
    bundles.clearMismatch?.();
    if (before.sha === last) {
      lastMarker = marker;
      return;
    }
    onReady();
    const stale = () => {
      const after = ready(session);
      return !after || after.branch !== pinned.branch || after.config !== pinned.config || after.contract !== pinned.contract || after.sha !== before.sha || after.sourcePath !== before.sourcePath;
    };
    const sourceAt = Date.now();
    const started = performance.now();
    try {
      const result = await (compile ? compile() : buildAddressed(before.sourcePath, mode, stats => console.log("DEV_BUILD_PROFILE " + JSON.stringify(stats))));
      if (stale()) return;
      if (before.contract === DEV_CONTRACT_V2) {
        const { "app.js": app, "app.css": style, "render-worker.js": worker } =
          Object.fromEntries(result.outputFiles.map(file => [basename(file.path), file.contents]));
        if (!app || !style || !worker) throw new Error("Неполный DEV bundle");
        const confirmed = writeDevStatus(session, {
          state: "running",
          kind: "frontend",
          sourceSha: before.sha,
          generation: Date.now(),
          bundleSha256: hash(app, worker),
          cssSha256: hash(style),
        });
        if (!confirmed) throw new Error("DEV frontend running status rejected");
      }
      bundles.publish(result.outputFiles, before.branch + " · " + before.sha.slice(0, 8), {
        sourceAt,
        buildMs: performance.now() - started,
      }, {
        branch: before.branch,
        sha: before.sha,
        version: readVersion(before.sourcePath),
      });
    } catch (error) {
      if (stale()) return;
      if (before.contract === DEV_CONTRACT_V2) {
        writeDevStatus(session, { state: "pending", kind: "frontend", sourceSha: before.sha, generation: Date.now(), error: error.message });
      }
      console.error(error.message);
      bundles.fail();
    }
    last = before.sha;
    lastMarker = marker;
  };
}

function page({ code = "", css = "" }, native) {
  const hidden = native ? ".topbar :is(.branch-label,.update-action,[title*=\"Preview\"])" :
    ".topbar :is(.window-controls,.branch-label,.update-action,[title*=\"Preview\"])";
  return `<!doctype html><html lang="ru" data-code="${code}" data-css="${css}" data-native="${native ? "true" : "false"}" data-native-label="main">
  <head><meta charset="utf-8"><title>DEV · drmLLMstudio</title>
  ${css ? '<link rel="stylesheet" id="style" href="./' + css + '/app.css">' : ""}
  <style>
    #dev {position:fixed;bottom:0;left:0;z-index:9999;background:#123d4c;color:#dbffff;
      font:12px system-ui;padding:2px 8px;pointer-events:none}
    ${hidden} {display:none}
  </style></head>
  <body><div id="root"></div><span id="dev" role="status">DEV · подключение…</span>
  <script type="module" src="./client.js"></script>
  </body></html>`;
}

async function readJson(req) {
  let size = 0;
  const chunks = [];
  for await (const chunk of req) {
    size += chunk.length;
    if (size > 16384) throw new Error("Слишком большой DEV request");
    chunks.push(chunk);
  }
  return JSON.parse(Buffer.concat(chunks).toString("utf8"));
}

export function serve(bundles, options = {}) {
  const prefix = options.prefix ?? "/" + randomBytes(16).toString("hex") + "/";
  if (!/^\/[a-f0-9]{32}\/$/.test(prefix)) throw new Error("Некорректный DEV prefix");
  const native = options.native === true;
  const server = createServer((req, res) => {
    void (async () => {
      const host = "127.0.0.1:" + server.address().port;
      const origin = "http://" + host;
      if (!req.url.startsWith(prefix) || req.url.includes("?") || req.headers.host !== host ||
          (req.headers.origin && req.headers.origin !== origin) ||
          (req.method === "POST" && req.headers.origin !== origin)) {
        res.writeHead(403).end();
        return;
      }
      const path = req.url.slice(prefix.length);
      if (req.method === "POST") {
        if (!["lifecycle", "restart/accept", "restart/block", "metrics", "disconnect"].includes(path)) {
          res.writeHead(403).end();
          return;
        }
        try {
          const body = await readJson(req);
          if (path === "lifecycle" && !updateLifecycle(bundles.lifecycle, body)) {
            res.writeHead(400).end();
            return;
          }
          if (path === "restart/accept" && !acceptRestart(bundles.lifecycle)) {
            res.writeHead(409).end();
            return;
          }
          if (path === "restart/block") blockRestart(bundles.lifecycle, body?.reason);
          if (path === "metrics") {
            if (!body || !["css", "component"].includes(body.kind) ||
                !Number.isFinite(body.latencyMs) || body.latencyMs < 0 || body.latencyMs > 600000 ||
                !Number.isFinite(body.buildMs) || body.buildMs < 0 || body.buildMs > 600000) {
              res.writeHead(400).end();
              return;
            }
            bundles.metric(body);
          }
          if (path === "disconnect") disconnectLifecycle(bundles.lifecycle);
          res.writeHead(204).end();
          return;
        } catch {
          res.writeHead(400).end();
          return;
        }
      }
      if (req.method !== "GET") {
        res.writeHead(403).end();
        return;
      }
      const data = path === "" ? page(bundles.status(), native) : path === "client.js" ? client :
        path === "client-core.mjs" ? clientCore : path === "status" ? JSON.stringify(bundles.status()) :
        path === "metrics" ? JSON.stringify(bundles.metrics()) : bundles.get(path);
      if (data === undefined) return res.writeHead(404).end();
      const type = path === "" ? "text/html" : path === "status" || path === "metrics" ? "application/json" :
        path.endsWith(".css") ? "text/css" : "text/javascript";
      const connect = native ? "connect-src 'self' ipc: http://ipc.localhost" : "connect-src 'self'";
      res.writeHead(200, {
        "Content-Type": type + "; charset=utf-8",
        "Cache-Control": "no-store",
        "Referrer-Policy": "no-referrer",
        "X-Content-Type-Options": "nosniff",
        "Cross-Origin-Resource-Policy": "same-origin",
        "Content-Security-Policy": "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; " +
          connect + "; img-src 'self' data:; worker-src 'self'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'",
      });
      res.end(data);
    })().catch(() => {
      if (!res.headersSent) res.writeHead(500);
      res.end();
    });
  });
  return { server, prefix };
}

export function readEndpoint(session) {
  try {
    const canonical = secureSession(session);
    const path = join(canonical, "endpoint.json");
    rejectSymlinkAncestors(path);
    const metadata = lstatSync(path);
    if (!metadata.isFile() || metadata.isSymbolicLink() || metadata.size > 256) return null;
    const value = JSON.parse(readFileSync(path, "utf8"));
    if (Object.keys(value).sort().join(",") !== "port,prefix" ||
        !Number.isInteger(value.port) || value.port < 1 || value.port > 65535 ||
        typeof value.prefix !== "string" || !/^\/[a-f0-9]{32}\/$/.test(value.prefix)) return null;
    return { port: value.port, prefix: value.prefix };
  } catch {
    return null;
  }
}

function endpoint(session) {
  if (!session) return { port: 0, prefix: "/" + randomBytes(16).toString("hex") + "/" };
  const saved = readEndpoint(session);
  if (saved) return saved;
  if (existsSync(join(session, "endpoint.json"))) throw new Error("Повреждён endpoint.json; сохраните DEV origin вручную или используйте новую сессию");
  return { port: 0, prefix: "/" + randomBytes(16).toString("hex") + "/" };
}

function saveEndpoint(session, port, prefix) {
  if (!session) return;
  const canonical = secureSession(session);
  const target = join(canonical, "endpoint.json");
  rejectSymlinkAncestors(target);
  const temporary = join(canonical, `endpoint.${process.pid}.tmp`);
  writeFileSync(temporary, JSON.stringify({ port, prefix }), { mode: 0o600, flag: "wx" });
  renameSync(temporary, target);
}

function argumentsOf(args) {
  let session = null, native = null;
  for (let index = 0; index < args.length; index++) {
    const name = args[index], value = args[index + 1];
    if ((name === "--session" || name === "--native") && value) {
      if (name === "--session") session = value;
      else native = value;
      index++;
    } else throw new Error("node apps/desktop/dev/live.mjs [--session DIR] [--native EXE]");
  }
  if (native && !session) throw new Error("--native требует --session DIR для изолированных данных и stable origin");
  return { session, native };
}

async function start(args) {
  const { session, native } = argumentsOf(args);
  const bundles = store();
  let ctx = null;
  let timer = null;
  let supervisor = null;
  if (session) {
    const check = follow(resolve(session), bundles, undefined, native ? "native" : "browser", () => supervisor?.acceptReady());
    const tick = async () => {
      await check();
      timer = setTimeout(tick, 500);
    };
    void tick();
  } else {
    const config = options(root, "browser");
    const localVersion = readVersion(root) ?? "";
    let sourceAt = Date.now(), started = performance.now();
    config.plugins.push({ name: "dev-publish", setup(api) {
      api.onStart(() => { sourceAt = Date.now(); started = performance.now(); });
      api.onEnd(result => {
        if (result.errors.length) bundles.fail();
        else bundles.publish(result.outputFiles, "локальная копия", { sourceAt, buildMs: performance.now() - started }, { version: localVersion });
      });
    } });
    ctx = await context(config);
    await ctx.watch();
  }
  const address = endpoint(session ? resolve(session) : null);
  const { server, prefix } = serve(bundles, { prefix: address.prefix, native: Boolean(native) });
  server.listen(address.port, "127.0.0.1", () => {
    const port = server.address().port;
    saveEndpoint(session ? resolve(session) : null, port, prefix);
    const url = `http://127.0.0.1:${port}${prefix}`;
    console.log(url);
    if (native) {
      const initial = readySession(resolve(session));
      supervisor = createNativeSupervisor({ root: initial?.sourcePath ?? resolve(session, "source"), executable: native, session: resolve(session), url, state: bundles.lifecycle });
      supervisor.scheduleLaunch();
      console.log("DEV: r — безопасный restart, q — остановить сервер и окно");
    }
  });
  const shutdown = () => {
    if (timer) clearTimeout(timer);
    supervisor?.close();
    server.close();
    if (ctx) void ctx.dispose();
  };
  process.once("SIGINT", shutdown);
  process.once("SIGTERM", shutdown);
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  await start(process.argv.slice(2));
