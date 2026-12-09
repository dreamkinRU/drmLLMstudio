import { build } from "esbuild";
import { mkdir, copyFile } from "node:fs/promises";
await mkdir("dist", { recursive: true });
await build({ entryPoints: ["src/main.tsx"], bundle: true, minify: true,
  format: "esm", platform: "browser", target: "es2022", outfile: "dist/app.js",
  define: { "process.env.NODE_ENV": JSON.stringify("production") } });
await copyFile("index.html", "dist/index.html");
