import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { builtinModules } from "node:module";
import { build } from "esbuild";

const { outputFiles } = await build({
  stdin: {
    contents: 'export { ResourceSimulator } from "./ResourceSimulator"; import React from "react"; export { React }; export { renderToStaticMarkup } from "react-dom/server";',
    resolveDir: fileURLToPath(new URL("../src/components/", import.meta.url)),
    sourcefile: "resource-simulator-component.tsx",
    loader: "tsx",
  },
  bundle: true,
  platform: "node",
  format: "esm",
  banner: { js: 'import { createRequire } from "node:module"; const require = createRequire(`${process.cwd()}/`);' },
  write: false,
  loader: { ".css": "empty" },
  nodePaths: [fileURLToPath(new URL("../node_modules/", import.meta.url))],
  external: builtinModules.flatMap((name) => [name, `node:${name}`]),
});
const { ResourceSimulator, React, renderToStaticMarkup } = await import(
  "data:text/javascript;base64," + Buffer.from(outputFiles[0].contents).toString("base64")
);

test("Resource Simulator renders evidence states and UI warnings without fabricating measurements", () => {
  const html = renderToStaticMarkup(React.createElement(ResourceSimulator, {
    model: null,
    hardware: null,
    settings: { backend: "cpu", context: 2048, maxNewTokens: 128, threads: 4, gpuLayers: 0, responseMode: "model_default" },
    snapshot: null,
    nowMs: 1_800_000_000_000,
  }));
  assert.match(html, /Resource Simulator/);
  assert.match(html, /data-calibration-status="unknown"/);
  assert.match(html, /data-warning-id="unknown"/);
  assert.match(html, /data-testid="simulator-guidance" data-status="unknown"/);
  assert.match(html, /href="#performance-inspector-measurement">Перейти к замеру Performance Inspector<\/a>/);
  assert.match(html, /data-metric-id="ttft" data-status="unknown"/);
  assert.match(html, /Measured/);
  assert.match(html, /Estimated/);
  assert.doesNotMatch(html, /data-status="measured"/);
});

test("Resource Simulator gives an actionable stale measurement hint", () => {
  const nowMs = 1_800_000_000_000;
  const html = renderToStaticMarkup(React.createElement(ResourceSimulator, {
    model: {
      name: "fixture.gguf", sizeBytes: String(4 * 2 ** 30), sha256: "a".repeat(64), mode: "local",
      architecture: "llama", contextLength: 2048, layers: 1, embeddingLength: 1,
      attentionHeads: 1, kvHeads: 1, keyLength: 1, valueLength: 1,
    },
    hardware: {
      ramAvailableBytes: String(16 * 2 ** 30), ramTotalBytes: String(16 * 2 ** 30),
      gpus: [], architecture: "x86_64",
    },
    settings: { backend: "cpu", context: 2048, maxNewTokens: 128, threads: 4, gpuLayers: 0, responseMode: "model_default" },
    snapshot: {
      modelSha256: "a".repeat(64), contextLength: 2048, gpuLayers: 0, backend: "cpu",
      sampledAtUnixMs: nowMs - 600_001, gpuModelBufferMib: null, hostModelBufferMib: null,
      firstTokenMs: null, decodeTokensPerSecond: null, gpuTotalBytes: null, gpuFreeBytes: null,
      ramTotalBytes: null, ramAvailableBytes: null, device: null,
    },
    nowMs,
  }));
  assert.match(html, /data-calibration-status="stale"/);
  assert.match(html, /data-testid="simulator-guidance" data-status="stale"/);
  assert.match(html, /Выполните новый замер в Performance Inspector/);
});
