// Runner for adapter joint acceptance (ADAPTER_CONTRACT.md §6).
// Usage (after adapter PRs are merged into the current branch):
//   cd apps/desktop && npm ci   # provides esbuild + @tauri-apps/api types
//   node packages/visual/tests/adapter-joint/run.mjs
// Bundles entry.ts with esbuild, aliasing @tauri-apps/api/core to the host
// semantics mock, then executes the bundle and propagates its exit code.
import { createRequire } from "node:module";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..", "..", "..");
const require = createRequire(join(root, "apps", "desktop", "package.json"));
const esbuild = require("esbuild");

const outfile = join(tmpdir(), "drm-adapter-joint-bundle.mjs");
await esbuild.build({
  entryPoints: [join(here, "entry.ts")],
  bundle: true,
  format: "esm",
  platform: "node",
  outfile,
  alias: { "@tauri-apps/api/core": join(here, "mock-tauri.mjs") },
  logLevel: "error",
});

const result = spawnSync(process.execPath, [outfile], { stdio: "inherit" });
process.exit(result.status ?? 1);
