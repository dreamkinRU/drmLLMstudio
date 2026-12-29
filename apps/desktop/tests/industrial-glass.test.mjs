import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import { builtinModules } from "node:module";
import { build } from "esbuild";

const here = dirname(fileURLToPath(import.meta.url));
const srcDir = resolve(here, "../src");

async function bundleComponents(exports) {
  const stdin = [
    ...exports.map(e => typeof e === "string" ? `export { ${e} } from './${e}';` : `export { ${e.exports.join(", ")} } from './${e.from}';`),
    "import React from 'react'; export { React };",
    "export { renderToStaticMarkup } from 'react-dom/server';",
  ].join("\n");
  const { outputFiles } = await build({
    stdin: { contents: stdin, resolveDir: resolve(srcDir, "components"), sourcefile: "ig-entry.tsx", loader: "tsx" },
    bundle: true, platform: "node", format: "esm", write: false, logLevel: "silent",
    banner: { js: "import { createRequire } from 'node:module'; const require = createRequire(`${process.cwd()}/`);" },
    loader: { ".css": "empty" },
    nodePaths: [resolve(here, "../node_modules")],
    external: builtinModules.flatMap(name => [name, `node:${name}`]),
  });
  return import("data:text/javascript;base64," + Buffer.from(outputFiles[0].contents).toString("base64"));
}

const { NavRail, TelemetryView, TemperatureCard, ResourceGraph, Icon, SavedTurn, React, renderToStaticMarkup } = await bundleComponents([
  "NavRail", { from: "TelemetryPanel", exports: ["TelemetryPanel", "TelemetryView", "TemperatureCard"] }, "ResourceGraph", "Icon", "SavedTurn",
]);

const groups = [
  { id: "system", label: "Система", items: [
    { id: "chat", label: "Чат", compatName: "▣ Чат", icon: "chat", current: true, run() {} },
    { id: "agents", label: "Агенты", compatName: "Агенты", icon: "agents", future: true, disabled: true },
  ]},
  { id: "control", label: "Управление", items: [
    { id: "settings", label: "Настройки", compatName: "⚙ Настройки", icon: "settings", run() {} },
  ]},
];

test("collapsed rail: 56px state, svg icons, tooltips, no text labels visible", () => {
  const html = renderToStaticMarkup(React.createElement(NavRail, { groups, collapsed: true, onToggleCollapsed() {} }));
  assert.match(html, /rail-collapsed/);
  assert.match(html, /data-collapsed="true"/);
  assert.ok((html.match(/<svg/g) || []).length >= 3, "vector icons rendered");
  assert.match(html, /aria-label="▣ Чат"/, "legacy accessible name preserved");
  assert.match(html, /data-tip="Чат"/, "tooltip source present");
  assert.doesNotMatch(html, /nav-label">[^<]*[▣◈◔▤◫⊞✓⚙]/, "no emoji glyphs in visible labels");
});

test("expanded rail: group headers, labels, current page marked", () => {
  const html = renderToStaticMarkup(React.createElement(NavRail, { groups, collapsed: false, onToggleCollapsed() {} }));
  assert.match(html, /rail-expanded/);
  assert.match(html, /data-group="system"/);
  assert.match(html, />Система</);
  assert.match(html, /aria-current="page"/);
  assert.match(html, /data-tip=/);
});

test("future nav items are explicitly marked, never faked", () => {
  const html = renderToStaticMarkup(React.createElement(NavRail, { groups, collapsed: false, onToggleCollapsed() {} }));
  assert.match(html, /data-future="true"/);
  assert.match(html, /aria-disabled="true"/);
  assert.match(html, /disabled=""/);
  assert.match(html, /скоро/);
  assert.match(html, /не реализовано в текущем релизе/);
});

test("rail toggle exposes expanded state", () => {
  const html = renderToStaticMarkup(React.createElement(NavRail, { groups, collapsed: true, onToggleCollapsed() {} }));
  assert.match(html, /aria-expanded="false"/);
  assert.match(html, /aria-label="Развернуть панель навигации"/);
});

test("temperature without sensor shows no-data, never invented numbers", () => {
  const html = renderToStaticMarkup(React.createElement(TemperatureCard, { label: "CPU температура" }));
  assert.match(html, /data-quality="unknown"/);
  assert.match(html, /—/);
  assert.match(html, /нет данных/);
  assert.doesNotMatch(html, /°C/);
});

test("temperature with measured sensor shows value, unit and quality", () => {
  const html = renderToStaticMarkup(React.createElement(TemperatureCard, {
    label: "GPU температура",
    sensor: { value: 63, unit: "°C", timestamp: "2026-12-29T12:00:00Z", source: "sensor", quality: "measured", deviceId: "gpu0" },
  }));
  assert.match(html, /data-quality="measured"/);
  assert.match(html, /63/);
  assert.match(html, /°C/);
  assert.match(html, /измерено/);
  assert.match(html, /gpu0/);
});

test("telemetry view renders CPU+GPU cards and both graphs", () => {
  const html = renderToStaticMarkup(React.createElement(TelemetryView, {
    ramHistory: [40, 45, 50], vramHistory: [10, 20],
    cpuTemp: undefined, gpuTemp: { value: 71, unit: "°C", timestamp: "t", source: "sensor", quality: "stale" },
  }));
  assert.match(html, /data-testid="telemetry-panel"/);
  assert.match(html, /data-testid="temp-cpu"/);
  assert.match(html, /data-testid="temp-gpu"/);
  assert.match(html, /data-testid="resource-graph-ram"/);
  assert.match(html, /data-testid="resource-graph-vram"/);
  assert.match(html, /data-quality="stale"/);
  assert.match(html, /71/);
});

test("resource graph renders svg path for real samples and empty state without them", () => {
  const html = renderToStaticMarkup(React.createElement(ResourceGraph, { label: "RAM", samples: [10, 30, 20, 50], unit: "%" }));
  assert.match(html, /<svg/);
  assert.match(html, /class="rg-line"/);
  assert.match(html, /class="rg-area"/);
  assert.match(html, /50.0/);
  assert.match(html, /role="img"/);
  const empty = renderToStaticMarkup(React.createElement(ResourceGraph, { label: "VRAM", samples: [] }));
  assert.match(empty, /Нет данных/);
  assert.doesNotMatch(empty, /<svg/);
});

test("icon set renders svg without emoji for every nav icon", () => {
  for (const name of ["chat", "overview", "obs", "console", "agents", "providers", "models", "files", "patches", "code", "tasks", "plugins", "skills", "repositories", "markdown", "roadmap", "voice", "mcp", "screen", "auto", "router", "routing", "vibe", "sandbox", "palette", "diagnostics", "settings", "update", "resources", "gauge", "layout", "audit", "user", "bot"]) {
    const html = renderToStaticMarkup(React.createElement(Icon, { name }));
    assert.match(html, /<svg/, name);
    assert.match(html, /aria-hidden="true"/, name);
  }
});

test("saved turn keeps user/assistant message classes with vector avatar icons", () => {
  const entry = { generationId: "g1", sessionId: "s", prompt: "Привет", text: "Ответ модели", state: "completed", persistedSeq: "1" };
  const html = renderToStaticMarkup(React.createElement(SavedTurn, {
    entry, finishReason: undefined, latestSaved: true, generating: false, canContinue: false,
    onCopy() {}, onContinue() {},
  }));
  assert.match(html, /chat-message user/);
  assert.match(html, /chat-message assistant/);
  assert.match(html, /<svg/);
});

test("style.css carries Industrial Glass tokens, 3 density modes, 3 effects modes, rail and telemetry styles", () => {
  const css = readFileSync(resolve(srcDir, "style.css"), "utf8");
  for (const token of ["--ig-radius-lg", "--ig-blur", "--ig-hairline", "--ig-glow", "--rail-w-collapsed:56px", "--ig-chat-gap", "--ig-msg-pad"]) {
    assert.ok(css.includes(token), `token ${token}`);
  }
  for (const mode of ["density-compact", "density-comfortable", "density-spacious"]) {
    assert.ok(css.includes(mode), `density ${mode}`);
  }
  for (const mode of ["effects-quality", "effects-adaptive", ".economy"]) {
    assert.ok(css.includes(mode), `effects ${mode}`);
  }
  for (const sel of [".sidebar.rail-collapsed", ".rail-group-head", ".future-chip", ".temp-card", ".resource-graph", ".rg-line", ".chat-message.user", ".chat-message.assistant", ".rail-toggle", "grid-template-rows:minmax(0,1fr)"]) {
    assert.ok(css.includes(sel), `selector ${sel}`);
  }
});
