import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { mkdir, copyFile } from "node:fs/promises";
import { resolve } from "node:path";
const desktop = fileURLToPath(new URL("../../../../apps/desktop/", import.meta.url));
const require = createRequire(resolve(desktop, "package.json"));
const { build } = require("esbuild");
const here = fileURLToPath(new URL(".", import.meta.url));
const out = resolve(desktop, "dist-skin");
await mkdir(out, { recursive: true });
await build({ entryPoints: [resolve(here, "main.tsx")], bundle: true, minify: true,
  platform: "browser", format: "esm", target: "es2022",
  nodePaths: [resolve(desktop, "node_modules")],
  loader: { ".drmskin": "text" },
  define: { "process.env.NODE_ENV": JSON.stringify("production") },
  outfile: resolve(out, "app.js") });
await copyFile(resolve(here, "index.html"), resolve(out, "index.html"));
