import { build } from "esbuild";
import { mkdir, copyFile } from "node:fs/promises";
import { resolve } from "node:path";
await mkdir("dist", { recursive: true });
await build({ entryPoints: ["src/main.tsx"], bundle: true, minify: true,
  format: "esm", platform: "browser", target: "es2022", outfile: "dist/app.js",
  nodePaths: [resolve("node_modules")],
  loader: { ".drmskin": "text" },
  define: { "process.env.NODE_ENV": JSON.stringify("production") } });
// The worker uses a URL relative to app.js; bundle its own entry at that location.
await build({ entryPoints: ["../../packages/visual/plugins/drmrender/src/render-worker.ts"], bundle: true, minify: true,
  format: "esm", platform: "browser", target: "es2022", outfile: "dist/render-worker.js" });
await copyFile("index.html", "dist/index.html");
