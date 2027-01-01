import { createHash, randomBytes } from "node:crypto";
import { readFileSync, realpathSync, lstatSync } from "node:fs";
import { createServer } from "node:http";
import { basename, dirname, join, resolve, relative, isAbsolute, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { build, context } from "esbuild";

const dev = dirname(fileURLToPath(import.meta.url));
const root = resolve(dev, "../../..");
const dependencies = join(root, "apps/desktop/node_modules");
const client = readFileSync(join(dev, "client.js"));
const hash = (...files) => files.reduce((h, file) => h.update(file), createHash("sha256")).digest("hex");

export function ready(session) {
  try {
    const file = join(session, "ready.json"), source = join(session, "source");
    if (!lstatSync(file).isFile() || !lstatSync(source).isDirectory() ||
        realpathSync(source) !== join(realpathSync(session), "source")) return null;
    const marker = JSON.parse(readFileSync(file, "utf8"));
    if (marker.project !== "drmLLMstudio" || marker.state !== "ready" ||
        typeof marker.sha !== "string" || !/^[a-f0-9]{40}$/.test(marker.sha) ||
        marker.origin !== "https://github.com/dreamkinRU/drmLLMstudio.git" ||
        typeof marker.configSha256 !== "string" || !/^[a-f0-9]{64}$/.test(marker.configSha256) ||
        typeof marker.branch !== "string" || !/^(develop|feature\/[A-Za-z0-9][A-Za-z0-9_./-]*)$/.test(marker.branch) ||
        marker.branch.includes("..") || marker.branch.split("/").some(part =>
          !part || part.startsWith(".") || part.endsWith(".") || part.endsWith(".lock"))) return null;
    return {sha:marker.sha, branch:marker.branch, config:marker.configSha256};
  } catch {
    return null;
  }
}

function inside(base, path) {
  const part = relative(base, path);
  return part !== ".." && !part.startsWith(".." + sep) && !isAbsolute(part);
}

export function options(source) {
  const allowed = [source, dependencies, dev, join(root, "packages/visual")].map(p => realpathSync(p));
  return {
    absWorkingDir: source, outdir: ".dev-memory", write: false,
    entryPoints: { app: "apps/desktop/src/main.tsx", "render-worker": "packages/visual/plugins/drmrender/src/render-worker.ts" },
    format: "esm", platform: "browser", target: "es2022", bundle: true,
    nodePaths: [dependencies], loader: { ".drmskin": "text" },
    define: { "process.env.NODE_ENV": JSON.stringify("development") },
    plugins: [{
      name: "dev-browser",
      setup(api) {
        api.onResolve({filter: /^(\.\/adapters\/native-services|@tauri-apps\/api\/(core|window))$/},
          () => ({ path: join(dev, "fixture.ts") }));
        api.onResolve({filter: /^@tauri-apps\//}, () => ({errors:[{text:"IPC отключён в DEV"}]}));
        api.onLoad({filter: /.*/, namespace:"file"}, ({path}) => {
          const actual = realpathSync(path);
          if (!allowed.some(base => inside(base, actual))) throw new Error("Импорт вне источников DEV");
        });
      }
    }]
  };
}

// Храним два поколения для вкладок, начавших загрузку до замены.
export function store() {
  const generations = [];
  let status = {};
  return {
    status: () => status,
    get: path => generations[0]?.get(path) ?? generations[1]?.get(path),
    fail() { status = {...status, error:true}; },
    publish(files, source) {
      const { "app.js": app, "app.css": style, "render-worker.js": worker } =
        Object.fromEntries(files.map(f => [basename(f.path), f.contents]));
      const code = hash(app, worker), css = hash(style);
      generations.unshift(new Map([
        [code + "/app.js", app], [code + "/render-worker.js", worker], [css + "/app.css", style]
      ]));
      generations.length = 2;
      status = {code, css, source};
      console.log("DEV", source);
    }
  };
}

export function follow(session, bundles, compile = () => build(options(join(session, "source")))) {
  let last, pinned;
  return async function check() {
    const before = ready(session);
    if (!before || before.sha === last) return;
    pinned ??= before;
    if (pinned.branch !== before.branch || pinned.config !== before.config) return;
    const stale = () => {
      const after = ready(session);
      return !after || after.branch !== pinned.branch || after.config !== pinned.config || after.sha !== before.sha;
    };
    try {
      const result = await compile();
      if (stale()) return;
      bundles.publish(result.outputFiles, before.branch + " · " + before.sha.slice(0,8));
    } catch (error) {
      if (stale()) return;
      console.error(error.message);
      bundles.fail();
    }
    last = before.sha;
  };
}

function page({code = "", css = ""}) {
  return `<!doctype html><html lang="ru" data-code="${code}" data-css="${css}">
  <head><meta charset="utf-8"><title>DEV · drmLLMstudio</title>
  ${css ? '<link rel="stylesheet" id="style" href="./' + css + '/app.css">' : ""}
  <style>
    #dev {position:fixed;bottom:0;left:0;z-index:9999;background:#123d4c;color:#dbffff;
      font:12px system-ui;padding:2px 8px;pointer-events:none}
    .topbar :is(.window-controls,.branch-label,.update-action,[title*="Preview"]) {display:none}
  </style></head>
  <body><div id="root"></div><span id="dev">DEV · тестовые данные</span>
  <script type="module" src="./client.js"></script>
  ${code ? '<script type="module" src="./' + code + '/app.js"></script>' : ""}
  </body></html>`;
}

export function serve(bundles) {
  const prefix = "/" + randomBytes(16).toString("hex") + "/";
  const server = createServer((req, res) => {
    const host = "127.0.0.1:" + server.address().port;
    if (req.method !== "GET" || req.headers.host !== host || !req.url.startsWith(prefix) ||
        (req.headers.origin && req.headers.origin !== "http://" + host)) {
      res.writeHead(403).end();
      return;
    }
    const path = req.url.slice(prefix.length);
    const data = path === "" ? page(bundles.status()) : path === "client.js" ? client :
      path === "status" ? JSON.stringify(bundles.status()) : bundles.get(path);
    if (data === undefined) return res.writeHead(404).end();
    const type = path === "" ? "text/html" : path === "status" ? "application/json" :
      path.endsWith(".css") ? "text/css" : "text/javascript";
    res.writeHead(200, {
      "Content-Type": type + "; charset=utf-8", "Cache-Control":"no-store", "Referrer-Policy":"no-referrer",
      "X-Content-Type-Options":"nosniff", "Cross-Origin-Resource-Policy":"same-origin",
      "Content-Security-Policy":"default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; " +
        "connect-src 'self'; img-src 'self' data:; worker-src 'self'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'"
    });
    res.end(data);
  });
  return {server, prefix};
}

async function start(args) {
  if (args.length && (args.length !== 2 || args[0] !== "--session" || !args[1]))
    throw new Error("node apps/desktop/dev/live.mjs [--session DIR]");
  const bundles = store();
  if (args.length) {
    const check = follow(resolve(args[1]), bundles);
    const tick = async () => { await check(); setTimeout(tick, 500); };
    void tick();
  } else {
    const config = options(root);
    config.plugins.push({name:"dev-publish", setup(api) {
      api.onEnd(result => {
        if (result.errors.length) bundles.fail();
        else bundles.publish(result.outputFiles, "локальная копия");
      });
    }});
    const ctx = await context(config);
    await ctx.watch();
  }
  const {server, prefix} = serve(bundles);
  server.listen(0, "127.0.0.1", () => console.log("http://127.0.0.1:" + server.address().port + prefix));
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  await start(process.argv.slice(2));
