#!/usr/bin/env node
// Import-boundary check for adapter contract v0.1 (docs/contracts/ADAPTER_CONTRACT.md §4).
//
// Rules:
//  1. Only apps/desktop/src/adapters/** may import @tauri-apps/api or use __TAURI globals.
//  2. packages/** must never import @tauri-apps/api (platform-agnostic packages).
//  3. packages/** must never import from apps/desktop/** (dependency direction: app -> package).
//
// Known pre-migration violators are allowlisted below; the allowlist must shrink
// as migration proceeds and reach empty. CI may run with --strict to fail on any
// allowlisted violator once migration is complete.
//
// Usage: node scripts/check-no-tauri-imports.mjs [--strict]
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const strict = process.argv.includes("--strict");

const SCAN_ROOTS = ["apps/desktop/src", "packages"];
const SOURCE_EXTENSIONS = [".ts", ".tsx", ".mjs", ".mts", ".js", ".jsx"];
const ADAPTER_BOUNDARY = "apps/desktop/src/adapters/";

// Temporary allowlist: files that still import Tauri before migration completes.
// Every entry must be removed as its migration lands; do not add new entries.
const ALLOWLIST = new Set([
  "apps/desktop/src/main.tsx", // decomposition: follow-up issue (contract §4)
  "apps/desktop/src/localStream.ts", // stream migration deferred to contract v0.2 (§3.4)
  "apps/desktop/src/platform/diagnostics.ts", // replaced by adapter; delete after migration
]);

function* sourceFiles(dir) {
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) {
      yield* sourceFiles(path);
    } else if (SOURCE_EXTENSIONS.some((ext) => entry.endsWith(ext))) {
      yield path;
    }
  }
}

const violations = [];
const allowlisted = [];

for (const root of SCAN_ROOTS) {
  for (const file of sourceFiles(join(ROOT, root))) {
    const rel = relative(ROOT, file).split("\\").join("/");
    const source = readFileSync(file, "utf8");
    const isPackage = rel.startsWith("packages/");
    const inBoundary = rel.startsWith(ADAPTER_BOUNDARY);

    // Detect actual imports/uses, not string mentions (test harnesses may
    // reference the module name for aliasing or assert its absence).
    const tauriImport = [
      /from\s+["']@tauri-apps\//,
      /import\s+["']@tauri-apps\//,
      /import\s*\(\s*["']@tauri-apps\//,
      /require\s*\(\s*["']@tauri-apps\//,
      /__TAURI_INTERNALS__/,
      /__TAURI__/,
    ].some((pattern) => pattern.test(source));
    if (tauriImport && !inBoundary) {
      const entry = `${rel}: Tauri import outside adapter boundary`;
      if (isPackage || !ALLOWLIST.has(rel)) {
        violations.push(entry);
      } else {
        allowlisted.push(entry);
      }
    }
    if (isPackage && /from\s+["'](?:\.\.\/)+apps\/desktop\//.test(source)) {
      violations.push(`${rel}: package imports from apps/desktop (forbidden direction)`);
    }
  }
}

for (const entry of allowlisted) {
  console.log(`ALLOWLISTED ${entry}`);
}
if (allowlisted.length > 0 && !strict) {
  console.log(`\n${allowlisted.length} known pre-migration violator(s) allowlisted; shrink ALLOWLIST as migration lands.`);
}
if (violations.length > 0) {
  for (const entry of violations) {
    console.error(`VIOLATION ${entry}`);
  }
  process.exit(1);
}
if (strict && allowlisted.length > 0) {
  console.error(`\n--strict: ${allowlisted.length} allowlisted violator(s) remaining; migration incomplete.`);
  process.exit(1);
}
console.log("Import boundary check PASS");
