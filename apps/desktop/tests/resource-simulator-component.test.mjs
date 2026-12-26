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
  assert.match(html, /data-metric-id="ttft" data-status="unknown"/);
  assert.match(html, /Measured/);
  assert.match(html, /Estimated/);
  assert.doesNotMatch(html, /data-status="measured"/);
});
