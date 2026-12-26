import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { builtinModules } from "node:module";
import { build } from "esbuild";
import { fresh } from "../../../packages/visual/runtime.mjs";

const { outputFiles } = await build({
  stdin: {
    contents: 'export { RuleEditor } from "../../../../packages/visual/skin/RuleEditor"; import React from "react"; export { React }; export { renderToStaticMarkup } from "react-dom/server";',
    resolveDir: fileURLToPath(new URL("../src/visual/", import.meta.url)),
    sourcefile: "rule-editor-component.tsx",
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
const { RuleEditor, React, renderToStaticMarkup } = await import("data:text/javascript;base64," + Buffer.from(outputFiles[0].contents).toString("base64"));

const config = fresh();
config.rules.custom = [{
  version: 1,
  id: "CUSTOM-TEST",
  enabled: true,
  severity: "WARNING",
  condition: { type: "contrast", foreground: "text", background: "bg", minContrast: 6 },
  message: "Проверить контраст",
  fix: "Настроить цвета",
}];

test("Rule Editor renders custom controls without making Core Rules editable", () => {
  const html = renderToStaticMarkup(React.createElement(RuleEditor, { config, onChange: () => {} }));
  assert.match(html, /Custom Rules · contrast DSL v1/);
  assert.match(html, /aria-label="Порог CUSTOM-TEST"/);
  assert.match(html, /data-rule-id="CUSTOM-TEST"/);
  const editable = html.split('class="rule-editor-custom-list"')[1]?.split('class="rule-editor-actions"')[0] ?? "";
  assert.doesNotMatch(editable, /data-rule-id="CORE-SCHEMA"/);
  assert.doesNotMatch(editable, /data-rule-id="CORE-CONTRAST"/);
});

test("Rule Editor remains read-only when no change port is supplied", () => {
  const html = renderToStaticMarkup(React.createElement(RuleEditor, { config }));
  assert.doesNotMatch(html, /rule-editor-custom-list/);
  assert.doesNotMatch(html, /Добавить правило/);
  assert.match(html, /Core Rules доступны только для чтения/);
});
