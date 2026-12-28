import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { builtinModules } from "node:module";
import { build } from "esbuild";

const { outputFiles } = await build({
  stdin: {
    contents: "export { VirtualizedDialogueList } from './VirtualizedDialogueList'; export { CollapsibleSection } from './CollapsibleSection'; import React from 'react'; export { React }; export { renderToStaticMarkup } from 'react-dom/server';",
    resolveDir: fileURLToPath(new URL("../src/components/", import.meta.url)),
    sourcefile: "workspace-primitives.tsx",
    loader: "tsx",
  },
  bundle: true,
  platform: "node",
  format: "esm",
  banner: { js: "import { createRequire } from 'node:module'; const require = createRequire(`${process.cwd()}/`);" },
  write: false,
  loader: { ".css": "empty" },
  nodePaths: [fileURLToPath(new URL("../node_modules/", import.meta.url))],
  external: builtinModules.flatMap(name => [name, `node:${name}`]),
});
const { VirtualizedDialogueList, CollapsibleSection, React, renderToStaticMarkup } = await import(
  "data:text/javascript;base64," + Buffer.from(outputFiles[0].contents).toString("base64")
);

const entries = Array.from({ length: 5000 }, (_, index) => ({
  generationId: `bulk-${index}`,
  sessionId: "session",
  prompt: `Prompt ${index}`,
  text: `Answer ${index}`,
  state: "completed",
  persistedSeq: String(index),
}));

test("virtual dialogue list bounds initial DOM for 5000 records", () => {
  const html = renderToStaticMarkup(React.createElement(VirtualizedDialogueList, { entries, onSelect: () => {} }));
  assert.match(html, /data-dialogue-total="5000"/);
  assert.match(html, /height:240000px/);
  assert.ok((html.match(/virtual-dialogue-row/g) ?? []).length <= 12);
  assert.match(html, /Prompt 0/);
  assert.doesNotMatch(html, /Prompt 4999/);
});

test("small dialogue lists render every row", () => {
  const html = renderToStaticMarkup(React.createElement(VirtualizedDialogueList, { entries: entries.slice(0, 3), onSelect: () => {} }));
  assert.equal((html.match(/virtual-dialogue-row/g) ?? []).length, 3);
  assert.match(html, /Prompt 2/);
});

test("collapsible sections expose expanded and collapsed initial states", () => {
  const open = renderToStaticMarkup(React.createElement(CollapsibleSection, { id: "content", title: "Section" }, "Body"));
  assert.match(open, /aria-expanded="true"/);
  assert.match(open, /Body/);
  const closed = renderToStaticMarkup(React.createElement(CollapsibleSection, { id: "content", title: "Section", defaultOpen: false }, "Body"));
  assert.match(closed, /aria-expanded="false"/);
  assert.doesNotMatch(closed, /Body/);
});
