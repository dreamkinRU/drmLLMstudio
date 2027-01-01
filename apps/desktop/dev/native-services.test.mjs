import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const source = new URL("./native-services.ts", import.meta.url);
const mainSource = await readFile(new URL("../src-tauri/src/main.rs", import.meta.url), "utf8");
const stableCapability = JSON.parse(await readFile(new URL("../src-tauri/capabilities/diagnostics.json", import.meta.url), "utf8"));
const stableConfig = JSON.parse(await readFile(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
const compiled = await build({
  stdin: {
    contents: await readFile(source, "utf8"),
    resolveDir: fileURLToPath(new URL("./", import.meta.url)),
    sourcefile: "native-services.ts",
    loader: "ts",
  },
  bundle: true,
  format: "esm",
  platform: "node",
  write: false,
  plugins: [{
    name: "desktop-stub",
    setup(api) {
      api.onResolve({ filter: /src\/adapters\/native-services$/ }, () => ({ path: "desktop", namespace: "stub" }));
      api.onLoad({ filter: /.*/, namespace: "stub" }, () => ({
        contents: "export const nativeChatServices={core:'owned-core',isNativeHost:()=>true,checkPortableUpdate:()=>{throw Error('stable called')}};",
        loader: "js",
      }));
    },
  }],
});
const url = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString("base64")}`;
const { nativeChatServices } = await import(url);

test("native DEV сохраняет owned services и блокирует Stable operations", async () => {
  assert.equal(nativeChatServices.core, "owned-core");
  assert.equal(nativeChatServices.isNativeHost(), true);
  assert.deepEqual(await nativeChatServices.checkPortableUpdate(), {
    status: "disabled",
    message: "DEV · Stable updater отключён",
    version: null,
  });
  await assert.rejects(nativeChatServices.listPreviewReleases(), /недоступна в изолированном DEV/);
  await assert.rejects(nativeChatServices.updatePortable(), /недоступна в изолированном DEV/);
  await assert.rejects(nativeChatServices.saveTextFile(), /недоступна в изолированном DEV/);
});

test("DEV IPC является debug-only exact-origin allowlist без Stable permissions", () => {
  const start = mainSource.indexOf("const DEV_IPC_PERMISSIONS");
  const end = mainSource.indexOf("];", start);
  assert.ok(start >= 0 && end > start);
  const block = mainSource.slice(start, end);
  const permissions = Array.from(block.matchAll(/"([^"]+)"/g), match => match[1]);
  assert.deepEqual(permissions, [
    "allow-read-status",
    "allow-read-hardware",
    "allow-list-sessions",
    "allow-create-session",
    "allow-read-history",
    "allow-read-generation",
    "allow-read-dialogue-page",
    "allow-cancel-generation",
    "allow-list-local-models",
    "allow-select-local-model",
    "allow-configure-local-inference",
    "allow-generate-local",
    "allow-read-performance",
    "allow-read-obs-snapshot",
    "allow-emit-obs-event",
    "core:window:allow-close",
    "core:window:allow-minimize",
    "core:window:allow-toggle-maximize",
    "core:window:allow-start-dragging",
    "core:event:allow-listen",
    "core:event:allow-unlisten",
  ]);
  for (const forbidden of ["allow-save-text-file", "allow-check-portable-update", "allow-update-portable", "allow-start-model-download", "allow-cancel-model-download", "allow-list-preview-releases"]) {
    assert.ok(!permissions.includes(forbidden));
  }
  assert.ok(mainSource.includes(".local(false)"));
  assert.ok(mainSource.includes(".remote(options.ipc_origin()"));
  assert.ok(mainSource.includes(".data_directory(isolation.webview.clone())"));
  assert.ok(mainSource.includes("windows[0].create = false"));
  assert.ok(mainSource.indexOf("options.isolate()") < mainSource.indexOf("Host::new()"));
  assert.equal(stableCapability.remote, undefined);
  assert.equal(stableCapability.local, undefined);
  assert.deepEqual(stableConfig.app.security.capabilities, ["diagnostics"]);
  assert.ok(!stableConfig.app.security.csp.includes("unsafe-inline"));
  assert.ok(!stableConfig.app.security.csp.includes("unsafe-eval"));
});
