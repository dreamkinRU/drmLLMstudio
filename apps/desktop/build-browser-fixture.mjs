// Standalone static Visual preview using existing esbuild dependencies only.
import { build } from "esbuild";
import { mkdir, copyFile } from "node:fs/promises";
import { resolve } from "node:path";
const out = "dist/browser-fixture";
await mkdir(out, { recursive: true });
await build({ entryPoints: ["src/browser-fixture.tsx"], bundle: true, minify: true,
  format: "esm", platform: "browser", target: "es2022", outfile: out + "/app.js",
  nodePaths: [resolve("node_modules")],
  loader: { ".drmskin": "text" },
  define: { "process.env.NODE_ENV": JSON.stringify("production") } });
await build({ entryPoints: ["../../packages/visual/plugins/drmrender/src/render-worker.ts"], bundle: true, minify: true,
  format: "esm", platform: "browser", target: "es2022", outfile: out + "/render-worker.js" });
await copyFile("browser-fixture.html", out + "/index.html");
console.log("Browser fixture built: " + out + "/index.html (no native inference)");
